//! One stateful view, a virtual process list, and a background sampling task.
use crate::{
    chart::sparkline,
    metrics::{self, Collector, Process, Snapshot},
};
use gpui_kit::{
    component::{
        Icon, Sizable, TitleBar,
        input::{Input, InputEvent, InputState},
        tooltip::Tooltip,
    },
    prelude::*,
    *,
};
use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    sync::Arc,
    time::Duration,
};

const BG: u32 = 0x1c1b21;
const PANEL: u32 = 0x242329;
const BORDER: u32 = 0x323137;
const TEXT: u32 = 0xc6c4ce;
const MUTED: u32 = 0x85828e;
const BLUE: u32 = 0x779fbf;
const PINK: u32 = 0xb87a98;
const AMBER: u32 = 0xd49a43;
const GREEN: u32 = 0x82a59e;

actions!(monitor, [Search, Pause, Processes, Apps, Dismiss]);

#[derive(Default)]
struct History {
    cpu: VecDeque<f32>,
    memory: VecDeque<f32>,
}
impl History {
    fn push(&mut self, cpu: f32, memory: f32) {
        push(&mut self.cpu, cpu);
        push(&mut self.memory, memory);
    }
}
fn push(history: &mut VecDeque<f32>, value: f32) {
    if history.len() == 60 {
        history.pop_front();
    }
    history.push_back(value);
}

#[derive(Clone)]
struct Row {
    process: Process,
    count: usize,
}
#[derive(Clone, Copy, PartialEq)]
enum Sort {
    Name,
    Cpu,
    Memory,
    Threads,
    Pid,
}

pub struct Monitor {
    snapshot: Snapshot,
    fixture: bool,
    search: Entity<InputState>,
    focus: FocusHandle,
    apps: bool,
    paused: bool,
    show_charts: bool,
    interval: f32,
    interval_menu: bool,
    sort: Sort,
    descending: bool,
    selected: Option<u32>,
    rows: Arc<Vec<Row>>,
    histories: HashMap<(u32, u64), History>,
    app_histories: HashMap<String, History>,
    cpu: VecDeque<f32>,
    memory: VecDeque<f32>,
    disk_read: VecDeque<f32>,
    disk_write: VecDeque<f32>,
    network_rx: VecDeque<f32>,
    network_tx: VecDeque<f32>,
    _sampling: Option<Task<()>>,
    _search_subscription: Subscription,
}

impl Monitor {
    pub fn new(fixture: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        let subscription = cx.subscribe(&search, |s, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                s.rebuild_rows(cx);
                cx.notify();
            }
        });
        cx.bind_keys([
            KeyBinding::new("cmd-f", Search, Some("Monitor")),
            KeyBinding::new("space", Pause, Some("Monitor && !Input")),
            KeyBinding::new("cmd-1", Processes, Some("Monitor")),
            KeyBinding::new("cmd-2", Apps, Some("Monitor")),
            KeyBinding::new("escape", Dismiss, Some("Monitor")),
        ]);
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mut snapshot = metrics::fixture();
        if !fixture {
            snapshot.processes.clear();
            snapshot.cpu = 0.;
            snapshot.used_memory = 0;
            snapshot.total_memory = 0;
            snapshot.cores = 0;
            snapshot.uptime = 0;
            snapshot.disk_read_per_sec = 0.;
            snapshot.disk_write_per_sec = 0.;
            snapshot.network_rx_per_sec = 0.;
            snapshot.network_tx_per_sec = 0.;
            snapshot.gpu = None;
        }
        let mut s = Self {
            snapshot,
            fixture,
            search,
            focus,
            apps: false,
            paused: false,
            show_charts: true,
            interval: 1.,
            interval_menu: false,
            sort: Sort::Cpu,
            descending: true,
            selected: None,
            rows: Arc::new(Vec::new()),
            histories: HashMap::new(),
            app_histories: HashMap::new(),
            cpu: VecDeque::new(),
            memory: VecDeque::new(),
            disk_read: VecDeque::new(),
            disk_write: VecDeque::new(),
            network_rx: VecDeque::new(),
            network_tx: VecDeque::new(),
            _sampling: None,
            _search_subscription: subscription,
        };
        if fixture {
            // Only the explicit fixture mode contains synthetic history.
            for i in 0..60 {
                let mut sample = metrics::fixture();
                sample.cpu *= 0.8 + (i as f32 * 0.71).sin().abs() * 0.2;
                s.accept(sample, cx);
            }
        } else {
            // WeakEntity ends the loop when the view closes. No permanent frame loop.
            s._sampling = Some(cx.spawn(async move |view, cx| {
                let mut collector = cx
                    .background_executor()
                    .spawn(async { Collector::new() })
                    .await;
                loop {
                    let Ok((paused, interval)) = view.update(cx, |s, _| (s.paused, s.interval))
                    else {
                        break;
                    };
                    if !paused {
                        let (next, sample) = cx
                            .background_executor()
                            .spawn(async move {
                                let sample = collector.sample();
                                (collector, sample)
                            })
                            .await;
                        collector = next;
                        if view
                            .update(cx, |s, cx| {
                                if !s.paused {
                                    s.accept(sample, cx);
                                    cx.notify();
                                }
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                    cx.background_executor()
                        .timer(Duration::from_secs_f32(interval))
                        .await;
                }
            }));
        }
        s
    }

    fn accept(&mut self, sample: Snapshot, cx: &App) {
        push(&mut self.cpu, sample.cpu);
        push(&mut self.memory, sample.used_memory as f32);
        push(&mut self.disk_read, sample.disk_read_per_sec as f32);
        push(&mut self.disk_write, sample.disk_write_per_sec as f32);
        push(&mut self.network_rx, sample.network_rx_per_sec as f32);
        push(&mut self.network_tx, sample.network_tx_per_sec as f32);
        let identities: HashSet<_> = sample
            .processes
            .iter()
            .map(|p| (p.pid, p.start_time))
            .collect();
        self.histories.retain(|key, _| identities.contains(key));
        let mut apps: HashMap<String, (f32, u64)> = HashMap::new();
        for p in &sample.processes {
            self.histories
                .entry((p.pid, p.start_time))
                .or_default()
                .push(p.cpu, p.memory as f32);
            if let Some(app) = &p.app {
                let total = apps.entry(app.clone()).or_default();
                total.0 += p.cpu;
                total.1 += p.memory;
            }
        }
        self.app_histories.retain(|key, _| apps.contains_key(key));
        for (name, (cpu, memory)) in apps {
            self.app_histories
                .entry(name)
                .or_default()
                .push(cpu, memory as f32);
        }
        self.snapshot = sample;
        self.rebuild_rows(cx);
    }

    fn rebuild_rows(&mut self, cx: &App) {
        let query = self.search.read(cx).value().to_lowercase();
        let mut rows: Vec<Row> = if self.apps {
            let mut groups: BTreeMap<String, Row> = BTreeMap::new();
            for p in &self.snapshot.processes {
                let Some(name) = &p.app else {
                    continue;
                };
                if let Some(row) = groups.get_mut(name) {
                    row.process.cpu += p.cpu;
                    row.process.memory += p.memory;
                    row.process.threads = row.process.threads.zip(p.threads).map(|(a, b)| a + b);
                    row.process.pid = row.process.pid.min(p.pid);
                    row.count += 1;
                } else {
                    let mut process = p.clone();
                    process.name = name.clone();
                    groups.insert(name.clone(), Row { process, count: 1 });
                }
            }
            groups.into_values().collect()
        } else {
            self.snapshot
                .processes
                .iter()
                .map(|p| Row {
                    process: p.clone(),
                    count: 1,
                })
                .collect()
        };
        rows.retain(|r| {
            query.is_empty()
                || r.process.name.to_lowercase().contains(&query)
                || r.process.pid.to_string().contains(&query)
                || r.process.user.to_lowercase().contains(&query)
        });
        rows.sort_by(|a, b| {
            let cmp = match self.sort {
                Sort::Name => a
                    .process
                    .name
                    .to_lowercase()
                    .cmp(&b.process.name.to_lowercase()),
                Sort::Cpu => a.process.cpu.total_cmp(&b.process.cpu),
                Sort::Memory => a.process.memory.cmp(&b.process.memory),
                Sort::Threads => a.process.threads.cmp(&b.process.threads),
                Sort::Pid => a.process.pid.cmp(&b.process.pid),
            };
            (if self.descending { cmp.reverse() } else { cmp })
                .then(a.process.pid.cmp(&b.process.pid))
        });
        self.rows = Arc::new(rows);
    }
    fn choose_sort(&mut self, sort: Sort, cx: &mut Context<Self>) {
        self.descending = if self.sort == sort {
            !self.descending
        } else {
            sort != Sort::Name
        };
        self.sort = sort;
        self.rebuild_rows(cx);
        cx.notify();
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        TitleBar::new()
            .h(px(38.))
            .bg(rgb(PANEL))
            .border_color(rgb(BORDER))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .size_full()
                    .pr(px(10.))
                    .child(
                        div()
                            .flex()
                            .gap(px(1.))
                            .rounded(px(5.))
                            .border_1()
                            .border_color(rgb(BORDER))
                            .child(
                                button("processes", "Show processes", !self.apps)
                                    .px(px(10.))
                                    .child("Processes")
                                    .on_click(cx.listener(|s, _, w, cx| {
                                        s.apps = false;
                                        s.focus.focus(w, cx);
                                        s.rebuild_rows(cx);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                button("apps", "Show apps", self.apps)
                                    .px(px(10.))
                                    .child("Apps")
                                    .on_click(cx.listener(|s, _, w, cx| {
                                        s.apps = true;
                                        s.focus.focus(w, cx);
                                        s.rebuild_rows(cx);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        button(
                            "pause-toolbar",
                            if self.paused {
                                "Resume updates"
                            } else {
                                "Pause updates"
                            },
                            self.paused,
                        )
                        .gap(px(5.))
                        .child(icon(if self.paused { "play" } else { "pause" }))
                        .child(if self.paused { "Resume" } else { "Pause" })
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.paused = !s.paused;
                            cx.notify();
                        })),
                    )
                    .child(
                        button("charts", "Toggle resource charts", self.show_charts)
                            .child(icon("gauge"))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.show_charts = !s.show_charts;
                                cx.notify();
                            })),
                    )
                    .child(
                        button(
                            "interval",
                            format!("Refresh every {} seconds", self.interval),
                            self.interval_menu,
                        )
                        .gap(px(5.))
                        .child(icon("clock-3"))
                        .child(format!("{}s", self.interval))
                        .child(icon("chevron-down"))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.interval_menu = !s.interval_menu;
                            cx.notify();
                        })),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .w(px(240.))
                            .h(px(25.))
                            .rounded(px(5.))
                            .border_1()
                            .border_color(rgb(BORDER))
                            .bg(rgb(BG))
                            .child(
                                Input::new(&self.search)
                                    .id("search")
                                    .small()
                                    .appearance(false)
                                    .bordered(false)
                                    .cleanable(true)
                                    .prefix(icon("search"))
                                    .h(px(24.)),
                            ),
                    ),
            )
    }

    fn resources(&self) -> impl IntoElement {
        observed(div().id("resource-strip"))
            .flex()
            .h(px(82.))
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(BORDER))
            .child(
                panel("CPU", format!("{:.0}%", self.snapshot.cpu))
                    .child(chart(&self.cpu, AMBER, 100., 46.)),
            )
            .child(
                panel("Memory", bytes(self.snapshot.used_memory))
                    .child(chart(
                        &self.memory,
                        PINK,
                        self.snapshot.total_memory as f32,
                        39.,
                    ))
                    .child(
                        div().mt(px(3.)).h(px(4.)).bg(rgb(BORDER)).child(
                            div()
                                .h_full()
                                .w(relative(if self.snapshot.total_memory > 0 {
                                    self.snapshot.used_memory as f32
                                        / self.snapshot.total_memory as f32
                                } else {
                                    0.
                                }))
                                .bg(rgb(PINK)),
                        ),
                    ),
            )
            .child(
                panel(
                    "Disk",
                    rate(self.snapshot.disk_read_per_sec + self.snapshot.disk_write_per_sec),
                )
                .child(split_chart(
                    &self.disk_read,
                    &self.disk_write,
                    GREEN,
                    PINK,
                    "R",
                    "W",
                )),
            )
            .child(
                panel(
                    "Network",
                    rate(self.snapshot.network_rx_per_sec + self.snapshot.network_tx_per_sec),
                )
                .child(split_chart(
                    &self.network_rx,
                    &self.network_tx,
                    BLUE,
                    0xb96d7e,
                    "R",
                    "S",
                )),
            )
    }
    fn headers(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .h(px(26.))
            .flex_shrink_0()
            .bg(rgb(PANEL))
            .border_b_1()
            .border_color(rgb(BORDER))
            .text_color(rgb(MUTED))
            .text_size(px(11.))
            .child(
                observed(div().id("sort-name"))
                    .flex_1()
                    .min_w(px(130.))
                    .pl(px(12.))
                    .cursor_pointer()
                    .child(if self.apps { "App" } else { "Process" })
                    .on_click(cx.listener(|s, _, _, cx| s.choose_sort(Sort::Name, cx))),
            )
            .child(self.header("sort-cpu", "% CPU", 76., Sort::Cpu, cx))
            .child(cell("CPU history", 95.))
            .child(self.header("sort-memory", "RAM", 95., Sort::Memory, cx))
            .child(cell("RAM history", 95.))
            .child(self.header("sort-threads", "Thr", 55., Sort::Threads, cx))
            .child(self.header(
                "sort-pid",
                if self.apps { "Procs" } else { "PID" },
                72.,
                Sort::Pid,
                cx,
            ))
            .child(cell("User", 96.))
    }
    fn header(
        &self,
        id: &'static str,
        label: &str,
        width: f32,
        sort: Sort,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        observed(div().id(id))
            .w(px(width))
            .flex_shrink_0()
            .pr(px(10.))
            .text_right()
            .cursor_pointer()
            .child(format!(
                "{}{}",
                label,
                if self.sort == sort {
                    if self.descending { " ⌄" } else { " ⌃" }
                } else {
                    ""
                }
            ))
            .on_click(cx.listener(move |s, _, _, cx| s.choose_sort(sort, cx)))
    }
    fn row(&self, row: &Row, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &row.process;
        let pid = p.pid;
        let cpu = format!("{:.1}", p.cpu);
        let history = if self.apps {
            self.app_histories.get(&p.name)
        } else {
            self.histories.get(&(pid, p.start_time))
        };
        observed(div().id(SharedString::from(format!("row-{pid}"))))
            .aria_label(p.name.clone())
            .role(Role::Row)
            .flex()
            .items_center()
            .h(px(28.))
            .w_full()
            .text_size(px(12.))
            .cursor_default()
            .when(self.selected == Some(pid), |d| d.bg(rgb(0x39344f)))
            .hover(|d| d.bg(rgb(0x29262f)))
            .on_click(cx.listener(move |s, _, w, cx| {
                s.selected = Some(pid);
                s.focus.focus(w, cx);
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .flex_1()
                    .min_w(px(130.))
                    .pl(px(14.))
                    .overflow_hidden()
                    .child(
                        div()
                            .size(px(13.))
                            .rounded(px(3.))
                            .bg(rgb(0x707079))
                            .text_color(rgb(0xc7c8ce))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(if p.app.is_some() {
                                "app-window"
                            } else {
                                "terminal"
                            })),
                    )
                    .child(div().truncate().child(p.name.clone())),
            )
            .child(
                observed(div().id(SharedString::from(format!("cpu-{pid}"))))
                    .aria_label(cpu.clone())
                    .w(px(76.))
                    .flex_shrink_0()
                    .pr(px(10.))
                    .text_right()
                    .font_family("Menlo")
                    .text_color(rgb(MUTED))
                    .child(cpu),
            )
            .child(history_cell(history.map(|h| &h.cpu), BLUE, 100.))
            .child(
                cell(bytes(p.memory), 95.)
                    .text_right()
                    .font_family("Menlo")
                    .text_color(rgb(MUTED)),
            )
            .child(history_cell(
                history.map(|h| &h.memory),
                PINK,
                history.map_or(1., |h| max(&h.memory)),
            ))
            .child(
                cell(p.threads.map_or("—".into(), |n| n.to_string()), 55.)
                    .text_right()
                    .font_family("Menlo")
                    .text_color(rgb(MUTED)),
            )
            .child(
                cell(
                    if self.apps {
                        row.count.to_string()
                    } else {
                        pid.to_string()
                    },
                    72.,
                )
                .text_right()
                .font_family("Menlo")
                .text_color(rgb(MUTED)),
            )
            .child(cell(p.user.clone(), 96.).truncate().text_color(rgb(MUTED)))
    }
    fn footer(&self) -> impl IntoElement {
        let status = format!(
            "{}System {:.1}% · {} cores · up {}h {}m · {}s window{}",
            if self.paused { "Paused · " } else { "" },
            self.snapshot.cpu,
            self.snapshot.cores,
            self.snapshot.uptime / 3600,
            (self.snapshot.uptime / 60) % 60,
            60. * self.interval,
            if self.fixture { " · Fixture" } else { "" }
        );
        observed(div().id("status"))
            .aria_label(status.clone())
            .flex()
            .items_center()
            .justify_between()
            .h(px(30.))
            .flex_shrink_0()
            .px(px(12.))
            .bg(rgb(PANEL))
            .border_t_1()
            .border_color(rgb(BORDER))
            .child(format!(
                "{} {}",
                self.rows.len(),
                if self.apps { "apps" } else { "processes" }
            ))
            .child(
                div()
                    .text_size(px(10.))
                    .font_family("Menlo")
                    .text_color(rgb(MUTED))
                    .child(status),
            )
    }
    fn interval_popup(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .absolute()
            .top(px(35.))
            .left(px(320.))
            .w(px(175.))
            .p(px(5.))
            .rounded(px(7.))
            .shadow_lg()
            .border_1()
            .border_color(rgb(0x49454f))
            .bg(rgb(0x302d35))
            .children([0.5, 1., 2., 5.].into_iter().map(|seconds| {
                button(
                    format!("rate-{seconds}"),
                    format!("Refresh every {seconds} seconds"),
                    self.interval == seconds,
                )
                .w_full()
                .justify_start()
                .child(format!(
                    "{} {seconds} seconds",
                    if self.interval == seconds {
                        "✓"
                    } else {
                        "  "
                    }
                ))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.interval = seconds;
                    s.interval_menu = false;
                    s.cpu.clear();
                    s.memory.clear();
                    s.disk_read.clear();
                    s.disk_write.clear();
                    s.network_rx.clear();
                    s.network_tx.clear();
                    s.histories.clear();
                    s.app_histories.clear();
                    cx.notify();
                }))
            }))
            .child(div().h(px(1.)).my(px(4.)).bg(rgb(0x49454f)))
            .child(
                button(
                    "pause",
                    if self.paused {
                        "Resume updates"
                    } else {
                        "Pause updates"
                    },
                    self.paused,
                )
                .w_full()
                .justify_start()
                .child(if self.paused {
                    "Resume updates"
                } else {
                    "Pause updates"
                })
                .on_click(cx.listener(|s, _, _, cx| {
                    s.paused = !s.paused;
                    s.interval_menu = false;
                    cx.notify();
                })),
            )
    }
}

impl Render for Monitor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .font_family(".AppleSystemUIFont")
            .text_size(px(12.))
            .key_context("Monitor")
            .track_focus(&self.focus)
            .on_action(cx.listener(|s, _: &Search, w, cx| {
                s.search.update(cx, |input, cx| input.focus(w, cx));
            }))
            .on_action(cx.listener(|s, _: &Pause, _, cx| {
                s.paused = !s.paused;
                cx.notify();
            }))
            .on_action(cx.listener(|s, _: &Processes, _, cx| {
                s.apps = false;
                s.rebuild_rows(cx);
                cx.notify();
            }))
            .on_action(cx.listener(|s, _: &Apps, _, cx| {
                s.apps = true;
                s.rebuild_rows(cx);
                cx.notify();
            }))
            .on_action(cx.listener(|s, _: &Dismiss, w, cx| {
                s.interval_menu = false;
                s.focus.focus(w, cx);
                cx.notify();
            }))
            .child(self.toolbar(cx))
            .when(self.show_charts, |d| d.child(self.resources()))
            .child(self.headers(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .when(self.rows.is_empty(), |d| {
                        d.child(
                            observed(div().id("empty"))
                                .aria_label("No matching processes")
                                .size_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_color(rgb(MUTED))
                                .child(if self.snapshot.total_memory == 0 {
                                    "Collecting system metrics…"
                                } else {
                                    "No matching processes"
                                }),
                        )
                    })
                    .when(!self.rows.is_empty(), |d| {
                        d.child(
                            uniform_list(
                                "process-list",
                                self.rows.len(),
                                cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                                    range
                                        .map(|i| s.row(&s.rows[i], cx).into_any_element())
                                        .collect::<Vec<_>>()
                                }),
                            )
                            .size_full(),
                        )
                    }),
            )
            .child(self.footer())
            .when(self.interval_menu, |d| d.child(self.interval_popup(cx)))
    }
}

fn observed(div: Stateful<Div>) -> gpui_kit::base::ObservedElement<Stateful<Div>> {
    div.test_support()
}
fn button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    selected: bool,
) -> gpui_kit::base::ObservedElement<Stateful<Div>> {
    let label: SharedString = label.into();
    let tooltip = label.clone();
    observed(div().id(id.into()))
        .role(Role::Button)
        .aria_label(label)
        .flex()
        .items_center()
        .justify_center()
        .h(px(25.))
        .px(px(7.))
        .rounded(px(4.))
        .text_size(px(11.))
        .text_color(rgb(if selected { TEXT } else { MUTED }))
        .cursor_pointer()
        .bg(rgb(if selected { 0x454064 } else { 0x211f26 }))
        .border_1()
        .border_color(rgb(if selected { 0x7164ae } else { BORDER }))
        .hover(|d| d.bg(rgb(0x39343f)).text_color(rgb(TEXT)))
        .tooltip(move |w, cx| Tooltip::new(tooltip.clone()).build(w, cx))
}
fn icon(name: &str) -> Icon {
    Icon::default()
        .path(SharedString::from(format!("icons/{name}.svg")))
        .size(px(13.))
}
fn cell(text: impl Into<SharedString>, width: f32) -> Div {
    div()
        .w(px(width))
        .flex_shrink_0()
        .px(px(8.))
        .child(text.into())
}
fn bytes(value: u64) -> String {
    if value >= 1_000_000_000 {
        format!("{:.2} GB", value as f64 / 1_000_000_000.)
    } else {
        format!("{:.1} MB", value as f64 / 1_000_000.)
    }
}
fn rate(value: f64) -> String {
    if value >= 1_000_000. {
        format!("{:.1} MB/s", value / 1_000_000.)
    } else {
        format!("{:.0} KB/s", value / 1_000.)
    }
}
fn max(values: &VecDeque<f32>) -> f32 {
    values.iter().copied().fold(1., f32::max) * 1.1
}
fn chart(values: &VecDeque<f32>, color: u32, max: f32, height: f32) -> Div {
    div()
        .h(px(height))
        .w_full()
        .bg(rgb(0x29272e))
        .child(sparkline(values.iter().copied().collect(), color, max))
}
fn history_cell(values: Option<&VecDeque<f32>>, color: u32, max: f32) -> Div {
    div().w(px(95.)).flex_shrink_0().pl(px(10.)).child(
        div()
            .w(px(65.))
            .h(px(13.))
            .bg(rgb(0x242227))
            .when_some(values, |d, v| {
                d.child(sparkline(v.iter().copied().collect(), color, max))
            }),
    )
}
fn panel(title: &'static str, value: String) -> Div {
    div()
        .relative()
        .flex_1()
        .min_w_0()
        .h_full()
        .px(px(14.))
        .py(px(6.))
        .border_r_1()
        .border_color(rgb(BORDER))
        .child(
            div()
                .flex()
                .justify_between()
                .h(px(19.))
                .text_color(rgb(MUTED))
                .child(title)
                .child(
                    div()
                        .font_family("Menlo")
                        .text_color(rgb(TEXT))
                        .child(value),
                ),
        )
}
fn split_chart(
    top: &VecDeque<f32>,
    bottom: &VecDeque<f32>,
    a: u32,
    b: u32,
    top_label: &'static str,
    bottom_label: &'static str,
) -> Div {
    div()
        .relative()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(chart(top, a, max(top), 23.))
        .child(chart(bottom, b, max(bottom), 21.))
        .child(
            div()
                .absolute()
                .top_0()
                .left(px(4.))
                .text_size(px(8.))
                .text_color(rgb(MUTED))
                .child(top_label),
        )
        .child(
            div()
                .absolute()
                .top(px(25.))
                .left(px(4.))
                .text_size(px(8.))
                .text_color(rgb(MUTED))
                .child(bottom_label),
        )
}
