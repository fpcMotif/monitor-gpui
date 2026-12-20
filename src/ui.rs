//! One stateful view, a virtual process list, and a background sampling task.
use crate::{
    chart::sparkline,
    metrics::{self, Collector, Process, Snapshot},
};
use gpui_kit::{
    component::{
        Icon, Sizable, Theme, TitleBar,
        input::{Input, InputEvent, InputState},
        tooltip::Tooltip,
    },
    prelude::*,
    *,
};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    sync::Arc,
    time::Duration,
};

// Names follow the Monitor GPUI design system tokens, measured from Reaper Monitor.
const BG: u32 = 0x1c1c20; // surface-base
const PANEL: u32 = 0x232328; // surface-panel
const RAISED: u32 = 0x27272c; // surface-raised
const CELL: u32 = 0x242428; // surface-cell
const PLOT: u32 = 0x2c2c30; // surface-plot
const BORDER: u32 = 0x323236; // line
const SUBTLE: u32 = 0x2c2c30; // line-subtle
const TEXT: u32 = 0xd5d6e0; // text
const MUTED: u32 = 0x7e7f8a; // text-muted
const FAINT: u32 = 0x595962; // text-faint
const ACCENT: u32 = 0x7478c6; // accent
const ACCENT_SOFT: u32 = 0x3e3e67; // accent-soft
const AMBER: u32 = 0xca9437; // data-cpu
const ROSE: u32 = 0xa9778f; // data-memory
const SLATE: u32 = 0x515764; // data-memory-free
const SAGE: u32 = 0x8da69f; // data-disk-read
const MAUVE: u32 = 0xa388a1; // data-disk-write
const BLUE: u32 = 0x8499c0; // data-net-receive
const CORAL: u32 = 0xb17173; // data-net-send
const MONO: &str = ".AppleSystemUIFontMonospaced";
// Chart area fill opacities: CPU is a near-solid block, other series a light wash.
const CPU_FILL: f32 = 0.8;
const WASH: f32 = 0.24;

actions!(monitor, [Search, Pause, Processes, Apps, Dismiss]);

#[derive(Default)]
struct History {
    cpu: VecDeque<f32>,
    memory: VecDeque<f32>,
}
impl History {
    /// Records each measured value. An unknown value gets no stand-in zero.
    fn push(&mut self, cpu: Option<f32>, memory: Option<u64>) {
        if let Some(cpu) = cpu {
            push(&mut self.cpu, cpu);
        }
        if let Some(memory) = memory {
            push(&mut self.memory, memory as f32);
        }
    }
}
fn push(history: &mut VecDeque<f32>, value: f32) {
    if history.len() == 60 {
        history.pop_front();
    }
    history.push_back(value);
}

#[derive(Clone, PartialEq)]
struct Row {
    process: Process,
    count: usize,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Sort {
    Name,
    Cpu,
    Memory,
    Threads,
    Pid,
}

impl Sort {
    pub const ALL: [Sort; 5] = [
        Sort::Name,
        Sort::Cpu,
        Sort::Memory,
        Sort::Threads,
        Sort::Pid,
    ];
}

/// Which charts and columns the dashboard shows. Default matches the measured layout.
#[derive(Clone, Copy)]
struct Layout {
    cpu: bool,
    memory: bool,
    disk: bool,
    network: bool,
    cpu_column: bool,
    memory_column: bool,
    threads: bool,
    pid: bool,
    user: bool,
}

impl Layout {
    fn all() -> Self {
        Self {
            cpu: true,
            memory: true,
            disk: true,
            network: true,
            cpu_column: true,
            memory_column: true,
            threads: true,
            pid: true,
            user: true,
        }
    }

    fn memory() -> Self {
        Self {
            cpu: false,
            memory: true,
            disk: false,
            network: false,
            cpu_column: false,
            memory_column: true,
            threads: false,
            pid: false,
            user: false,
        }
    }

    fn processes() -> Self {
        Self {
            cpu: false,
            memory: false,
            disk: false,
            network: false,
            cpu_column: true,
            memory_column: true,
            threads: false,
            pid: true,
            user: true,
        }
    }

    fn any_panel(&self) -> bool {
        self.cpu || self.memory || self.disk || self.network
    }
}

/// The open sub-panel. A bare pid cannot tell an app group from its minimum-pid process.
#[derive(Clone, PartialEq, Eq)]
enum Detail {
    Process { pid: u32, start: u64 },
    App { name: String },
}

pub struct Monitor {
    snapshot: Snapshot,
    fixture: bool,
    search: Entity<InputState>,
    focus: FocusHandle,
    apps: bool,
    paused: bool,
    show_charts: bool,
    layout: Layout,
    view_menu: bool,
    interval: f32,
    interval_menu: bool,
    sort: Sort,
    descending: bool,
    detail: Option<Detail>,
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
        apply_theme(cx);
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
            layout: Layout::all(),
            view_menu: false,
            interval: 1.,
            interval_menu: false,
            sort: Sort::Cpu,
            descending: true,
            detail: None,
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
        let mut apps: HashMap<String, (Option<f32>, Option<u64>)> = HashMap::new();
        for p in &sample.processes {
            self.histories
                .entry((p.pid, p.start_time))
                .or_default()
                .push(p.cpu, p.memory);
            if let Some(app) = &p.app {
                let (cpu, memory) = apps.entry(app.clone()).or_insert((Some(0.), Some(0)));
                *cpu = app_total(*cpu, p.cpu);
                *memory = app_total(*memory, p.memory);
            }
        }
        self.app_histories.retain(|key, _| apps.contains_key(key));
        for (name, (cpu, memory)) in apps {
            self.app_histories
                .entry(name)
                .or_default()
                .push(cpu, memory);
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
                    row.process.cpu = app_total(row.process.cpu, p.cpu);
                    row.process.memory = app_total(row.process.memory, p.memory);
                    row.process.threads = app_total(row.process.threads, p.threads);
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
        // Unknown values sort last in both directions. The direction orders known values only.
        let unknown = |p: &Process| match self.sort {
            Sort::Cpu => p.cpu.is_none(),
            Sort::Memory => p.memory.is_none(),
            Sort::Threads => p.threads.is_none(),
            Sort::Name | Sort::Pid => false,
        };
        let mut keyed: Vec<(String, Row)> = rows
            .into_iter()
            .map(|row| {
                let key = if self.sort == Sort::Name {
                    row.process.name.to_lowercase()
                } else {
                    String::new()
                };
                (key, row)
            })
            .collect();
        keyed.sort_by(|(a_key, a), (b_key, b)| {
            let cmp = match self.sort {
                Sort::Name => a_key.cmp(b_key),
                Sort::Cpu => a
                    .process
                    .cpu
                    .zip(b.process.cpu)
                    .map_or(Ordering::Equal, |(a, b)| a.total_cmp(&b)),
                Sort::Memory => a.process.memory.cmp(&b.process.memory),
                Sort::Threads => a.process.threads.cmp(&b.process.threads),
                Sort::Pid => a.process.pid.cmp(&b.process.pid),
            };
            unknown(&a.process)
                .cmp(&unknown(&b.process))
                .then(if self.descending { cmp.reverse() } else { cmp })
                .then(a.process.pid.cmp(&b.process.pid))
        });
        let rows: Vec<Row> = keyed.into_iter().map(|(_, row)| row).collect();
        // A quiet sample repeats the same rows. Keep the allocation the list already holds.
        if self.rows.as_ref() != rows.as_slice() {
            self.rows = Arc::new(rows);
        }
        self.retain_detail();
    }

    fn row_detail(row: &Row, apps: bool) -> Detail {
        if apps {
            Detail::App {
                name: row.process.name.clone(),
            }
        } else {
            Detail::Process {
                pid: row.process.pid,
                start: row.process.start_time,
            }
        }
    }

    fn open_member(&mut self, pid: u32) {
        let Some(process) = self.snapshot.processes.iter().find(|p| p.pid == pid) else {
            return;
        };
        self.detail = Some(Detail::Process {
            pid: process.pid,
            start: process.start_time,
        });
    }

    fn set_apps(&mut self, apps: bool, cx: &mut Context<Self>) {
        self.apps = apps;
        self.detail = None;
        self.rebuild_rows(cx);
    }

    /// Close the panel when its subject leaves the list. A process opened from an
    /// app member has no table row, so it stays while that process is still sampled.
    fn retain_detail(&mut self) {
        let visible = match &self.detail {
            Some(Detail::Process { pid, start }) => {
                let alive = self
                    .snapshot
                    .processes
                    .iter()
                    .any(|p| p.pid == *pid && p.start_time == *start);
                alive
                    && (self.apps
                        || self
                            .rows
                            .iter()
                            .any(|row| row.process.pid == *pid && row.process.start_time == *start))
            }
            Some(Detail::App { name }) => {
                self.apps && self.rows.iter().any(|row| &row.process.name == name)
            }
            None => return,
        };
        if !visible {
            self.detail = None;
        }
    }

    pub fn hold(&mut self, sample: Snapshot, cx: &mut Context<Self>) {
        self.paused = true;
        self.accept(sample, cx);
        cx.notify();
    }

    pub fn choose_sort(&mut self, sort: Sort, cx: &mut Context<Self>) {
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
                            .p(px(1.))
                            .rounded(px(5.))
                            .border_1()
                            .border_color(rgb(SUBTLE))
                            .bg(rgb(BG))
                            .child(
                                segment("processes", "Show processes", !self.apps)
                                    .child("Processes")
                                    .on_click(cx.listener(|s, _, w, cx| {
                                        s.set_apps(false, cx);
                                        s.focus.focus(w, cx);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                segment("apps", "Show apps", self.apps)
                                    .child("Apps")
                                    .on_click(cx.listener(|s, _, w, cx| {
                                        s.set_apps(true, cx);
                                        s.focus.focus(w, cx);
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
                        .child(
                            icon(if self.paused { "play" } else { "pause" })
                                .text_color(rgb(if self.paused { TEXT } else { FAINT })),
                        )
                        .child(if self.paused { "Resume" } else { "Pause" })
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.paused = !s.paused;
                            cx.notify();
                        })),
                    )
                    .child(
                        button("charts", "Toggle resource charts", self.show_charts)
                            .w(px(28.))
                            .child(icon("gauge").text_color(rgb(if self.show_charts {
                                TEXT
                            } else {
                                FAINT
                            })))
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
                        // A menu trigger sits in a recessed well and shows its value in full text.
                        .bg(rgb(BG))
                        .text_color(rgb(TEXT))
                        .child(icon("clock-3").text_color(rgb(FAINT)))
                        .child(format!("{}s", self.interval))
                        .child(icon("chevron-down").text_color(rgb(FAINT)))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.interval_menu = !s.interval_menu;
                            s.view_menu = false;
                            cx.notify();
                        })),
                    )
                    .child(
                        button("view", "Choose dashboard view", self.view_menu)
                            .child("View")
                            .child(icon("chevron-down").text_color(rgb(FAINT)))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.view_menu = !s.view_menu;
                                s.interval_menu = false;
                                cx.notify();
                            })),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .w(px(260.))
                            .h(px(26.))
                            .rounded(px(5.))
                            .border_1()
                            .border_color(rgb(BORDER))
                            .bg(rgb(BG))
                            .child(
                                Input::new(&self.search)
                                    .id("search")
                                    .xsmall()
                                    .appearance(false)
                                    .bordered(false)
                                    .cleanable(true)
                                    .prefix(icon("search").text_color(rgb(FAINT))),
                            ),
                    ),
            )
    }

    fn memory_panel(&self) -> impl IntoElement {
        observed(panel("Memory", bytes(self.snapshot.used_memory)).id("panel-memory"))
            .child(
                chart(
                    &self.memory,
                    ROSE,
                    WASH,
                    self.snapshot.total_memory as f32,
                    39.,
                )
                .mt(px(2.)),
            )
            .child(
                div()
                    .flex()
                    .gap(px(1.))
                    .mt(px(4.))
                    .h(px(5.))
                    .bg(rgb(BG))
                    .child(
                        div()
                            .h_full()
                            .w(relative(if self.snapshot.total_memory > 0 {
                                self.snapshot.used_memory as f32 / self.snapshot.total_memory as f32
                            } else {
                                0.
                            }))
                            .bg(rgb(ROSE)),
                    )
                    .child(div().h_full().flex_1().bg(rgb(SLATE))),
            )
    }

    fn resources(&self) -> impl IntoElement {
        observed(div().id("resource-strip"))
            .flex()
            .h(px(82.))
            .flex_shrink_0()
            .bg(rgb(PANEL))
            .border_b_1()
            .border_color(rgb(BORDER))
            .when(self.layout.cpu, |d| {
                d.child(
                    observed(panel("CPU", format!("{:.0}%", self.snapshot.cpu)).id("panel-cpu"))
                        .child(chart(&self.cpu, AMBER, CPU_FILL, 100., 50.)),
                )
            })
            .when(self.layout.memory, |d| d.child(self.memory_panel()))
            .when(self.layout.disk, |d| {
                d.child(
                    observed(
                        panel(
                            "Disk",
                            rate(
                                self.snapshot.disk_read_per_sec + self.snapshot.disk_write_per_sec,
                            ),
                        )
                        .id("panel-disk"),
                    )
                    .child(split_chart(
                        &self.disk_read,
                        &self.disk_write,
                        SAGE,
                        MAUVE,
                        "R",
                        "W",
                    )),
                )
            })
            .when(self.layout.network, |d| {
                d.child(
                    observed(
                        panel(
                            "Network",
                            rate(
                                self.snapshot.network_rx_per_sec + self.snapshot.network_tx_per_sec,
                            ),
                        )
                        .id("panel-network"),
                    )
                    .child(split_chart(
                        &self.network_rx,
                        &self.network_tx,
                        BLUE,
                        CORAL,
                        "R",
                        "S",
                    )),
                )
            })
    }
    fn headers(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .h(px(26.))
            .flex_shrink_0()
            .bg(rgb(PANEL))
            .border_b_1()
            .border_color(rgb(SUBTLE))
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
            .when(self.layout.cpu_column, |d| {
                d.child(self.header("sort-cpu", "% CPU", 76., Sort::Cpu, cx))
                    .child(cell("CPU history", 95.).text_center())
            })
            .when(self.layout.memory_column, |d| {
                d.child(self.header("sort-memory", "RAM", 95., Sort::Memory, cx))
                    .child(cell("RAM history", 95.).text_center())
            })
            .when(self.layout.threads, |d| {
                d.child(self.header("sort-threads", "Thr", 55., Sort::Threads, cx))
            })
            .when(self.layout.pid, |d| {
                d.child(self.header(
                    "sort-pid",
                    if self.apps { "Procs" } else { "PID" },
                    72.,
                    Sort::Pid,
                    cx,
                ))
            })
            .when(self.layout.user, |d| d.child(cell("User", 96.)))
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
            .flex()
            .items_center()
            .justify_end()
            .gap(px(3.))
            .w(px(width))
            .flex_shrink_0()
            .pr(px(10.))
            .cursor_pointer()
            .child(label.to_owned())
            .when(self.sort == sort, |d| {
                d.child(
                    icon(if self.descending {
                        "chevron-down"
                    } else {
                        "chevron-up"
                    })
                    .size(px(11.)),
                )
            })
            .on_click(cx.listener(move |s, _, _, cx| s.choose_sort(sort, cx)))
    }
    fn row(&self, row: &Row, cx: &mut Context<Self>) -> impl IntoElement {
        let p = &row.process;
        let pid = p.pid;
        let cpu = p.cpu.map_or("—".into(), |cpu| format!("{cpu:.1}"));
        let memory = p.memory.map_or("—".into(), bytes);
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
            .text_size(px(11.))
            .text_color(rgb(if self.row_selected(row) { TEXT } else { MUTED }))
            .cursor_pointer()
            .when(self.row_selected(row), |d| d.bg(rgb(ACCENT_SOFT)))
            .hover(|d| d.bg(rgb(RAISED)))
            .on_click(cx.listener({
                let detail = Self::row_detail(row, self.apps);
                move |s, _, w, cx| {
                    s.detail = (s.detail.as_ref() != Some(&detail)).then(|| detail.clone());
                    s.focus.focus(w, cx);
                    cx.notify();
                }
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .flex_1()
                    .min_w(px(130.))
                    .pl(px(12.))
                    .overflow_hidden()
                    .child(
                        div()
                            .flex_shrink_0()
                            .size(px(14.))
                            .rounded(px(3.))
                            .bg(rgb(FAINT))
                            .text_color(rgb(TEXT))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(if p.app.is_some() {
                                "app-window"
                            } else {
                                "terminal"
                            })),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .text_color(rgb(TEXT))
                            .child(p.name.clone()),
                    ),
            )
            .when(self.layout.cpu_column, |d| {
                d.child(
                    observed(div().id(SharedString::from(format!("cpu-{pid}"))))
                        .aria_label(cpu.clone())
                        .w(px(76.))
                        .flex_shrink_0()
                        .pr(px(10.))
                        .text_right()
                        .font_family(MONO)
                        .child(cpu),
                )
                .child(history_cell(history.map(|h| &h.cpu), BLUE, 0., 100.))
            })
            .when(self.layout.memory_column, |d| {
                d.child(
                    observed(div().id(SharedString::from(format!("memory-{pid}"))))
                        .aria_label(memory.clone())
                        .w(px(95.))
                        .flex_shrink_0()
                        .px(px(8.))
                        .text_right()
                        .font_family(MONO)
                        .child(memory),
                )
                .child(history_cell(
                    history.map(|h| &h.memory),
                    ROSE,
                    WASH,
                    history.map_or(1., |h| max(&h.memory)),
                ))
            })
            .when(self.layout.threads, |d| {
                d.child(
                    cell(p.threads.map_or("—".into(), |n| n.to_string()), 55.)
                        .text_right()
                        .font_family(MONO),
                )
            })
            .when(self.layout.pid, |d| {
                d.child(
                    cell(
                        if self.apps {
                            row.count.to_string()
                        } else {
                            pid.to_string()
                        },
                        72.,
                    )
                    .text_right()
                    .font_family(MONO),
                )
            })
            .when(self.layout.user, |d| {
                d.child(cell(p.user.clone(), 96.).truncate().font_family(MONO))
            })
    }
    fn row_selected(&self, row: &Row) -> bool {
        self.detail.as_ref() == Some(&Self::row_detail(row, self.apps))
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
                    .text_size(px(11.))
                    .font_family(MONO)
                    .text_color(rgb(FAINT))
                    .child(status),
            )
    }
    fn apply_layout(&mut self, layout: Layout, cx: &mut Context<Self>) {
        if layout.memory && !layout.cpu {
            self.sort = Sort::Memory;
            self.descending = true;
            self.rebuild_rows(cx);
        }
        self.layout = layout;
        self.show_charts = layout.any_panel();
        self.view_menu = false;
        cx.notify();
    }

    fn view_popup(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .absolute()
            .top(px(35.))
            .left(px(430.))
            .w(px(168.))
            .p(px(4.))
            .rounded(px(6.))
            .shadow_lg()
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(PANEL))
            .children(
                [
                    ("view-all", "All", Layout::all()),
                    ("view-memory", "Memory", Layout::memory()),
                    ("view-processes", "Processes", Layout::processes()),
                ]
                .into_iter()
                .map(|(id, label, layout)| {
                    segment(id, label, false)
                        .w_full()
                        .justify_start()
                        .child(label)
                        .on_click(cx.listener(move |s, _, _, cx| s.apply_layout(layout, cx)))
                }),
            )
    }

    fn interval_popup(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .absolute()
            .top(px(35.))
            .left(px(330.))
            .w(px(175.))
            .p(px(4.))
            .rounded(px(6.))
            .shadow_lg()
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(PANEL))
            .children([0.5, 1., 2., 5.].into_iter().map(|seconds| {
                segment(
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
            .child(div().h(px(1.)).my(px(4.)).bg(rgb(BORDER)))
            .child(
                segment(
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

    fn detail_sheet(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let (name, count, facts, history, members) = match self.detail.as_ref()? {
            Detail::Process { pid, start } => {
                let process = self
                    .snapshot
                    .processes
                    .iter()
                    .find(|p| p.pid == *pid && p.start_time == *start)?;
                (
                    process.name.clone(),
                    None,
                    vec![
                        ("detail-pid", "PID", process.pid.to_string()),
                        (
                            "detail-parent",
                            "Parent",
                            process.parent.map_or("—".into(), |pid| pid.to_string()),
                        ),
                        (
                            "detail-app",
                            "App",
                            process.app.clone().unwrap_or_else(|| "—".into()),
                        ),
                        ("detail-user", "User", process.user.clone()),
                        (
                            "detail-threads",
                            "Threads",
                            process.threads.map_or("—".into(), |n| n.to_string()),
                        ),
                        (
                            "detail-cpu",
                            "CPU",
                            process.cpu.map_or("—".into(), |cpu| format!("{cpu:.1}%")),
                        ),
                        (
                            "detail-memory",
                            "Memory",
                            process.memory.map_or("—".into(), bytes),
                        ),
                    ],
                    self.histories.get(&(*pid, *start)),
                    Vec::new(),
                )
            }
            Detail::App { name } => {
                let members: Vec<Process> = self
                    .snapshot
                    .processes
                    .iter()
                    .filter(|p| p.app.as_deref() == Some(name))
                    .cloned()
                    .collect();
                if members.is_empty() {
                    return None;
                }
                let cpu = members.iter().map(|p| p.cpu).fold(Some(0.), app_total);
                let memory = members.iter().map(|p| p.memory).fold(Some(0), app_total);
                let threads = members.iter().map(|p| p.threads).fold(Some(0), app_total);
                (
                    name.clone(),
                    Some(members.len()),
                    vec![
                        (
                            "detail-cpu",
                            "CPU",
                            cpu.map_or("—".into(), |cpu| format!("{cpu:.1}%")),
                        ),
                        ("detail-memory", "Memory", memory.map_or("—".into(), bytes)),
                        (
                            "detail-threads",
                            "Threads",
                            threads.map_or("—".into(), |n| n.to_string()),
                        ),
                    ],
                    self.app_histories.get(name),
                    members,
                )
            }
        };
        Some(
            observed(div().id("detail"))
                .aria_label(name.clone())
                .absolute()
                .bottom(px(30.))
                .left(px(0.))
                .right(px(0.))
                .h(px(196.))
                .flex()
                .flex_col()
                .bg(rgb(PANEL))
                .border_t_1()
                .border_color(rgb(BORDER))
                .shadow_lg()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .h(px(28.))
                        .flex_shrink_0()
                        .px(px(12.))
                        .border_b_1()
                        .border_color(rgb(SUBTLE))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .min_w_0()
                                .child(
                                    observed(div().id("detail-name"))
                                        .aria_label(name.clone())
                                        .text_size(px(12.))
                                        .text_color(rgb(TEXT))
                                        .child(name),
                                )
                                .when_some(count, |d, count| {
                                    d.child(
                                        observed(div().id("detail-count"))
                                            .aria_label(format!("{count} processes"))
                                            .text_size(px(11.))
                                            .text_color(rgb(MUTED))
                                            .child(format!("{count} processes")),
                                    )
                                }),
                        )
                        .child(
                            observed(div().id("detail-close"))
                                .role(Role::Button)
                                .aria_label("Close detail")
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(20.))
                                .rounded(px(4.))
                                .cursor_pointer()
                                .text_color(rgb(MUTED))
                                .text_size(px(12.))
                                .hover(|d| d.text_color(rgb(TEXT)).bg(rgb(RAISED)))
                                .child("×")
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.detail = None;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .child(
                            div()
                                .w(px(280.))
                                .flex_shrink_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .px(px(12.))
                                .py(px(8.))
                                .children(facts.into_iter().map(|(id, label, value)| {
                                    observed(div().id(id))
                                        .aria_label(value.clone())
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .h(px(18.))
                                        .text_size(px(11.))
                                        .child(div().text_color(rgb(MUTED)).child(label))
                                        .child(
                                            div()
                                                .font_family(MONO)
                                                .text_color(rgb(TEXT))
                                                .child(value),
                                        )
                                })),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .px(px(12.))
                                .py(px(8.))
                                .gap(px(6.))
                                .child(detail_plot(
                                    "detail-cpu-history",
                                    "CPU",
                                    history.map(|h| &h.cpu),
                                    AMBER,
                                    100.,
                                ))
                                .child(detail_plot(
                                    "detail-memory-history",
                                    "Memory",
                                    history.map(|h| &h.memory),
                                    ROSE,
                                    history.map_or(1., |h| max(&h.memory)),
                                )),
                        )
                        .when(!members.is_empty(), |d| {
                            d.child(
                                div()
                                    .w(px(320.))
                                    .flex_shrink_0()
                                    .h_full()
                                    .overflow_hidden()
                                    .border_l_1()
                                    .border_color(rgb(SUBTLE))
                                    .py(px(4.))
                                    .children(members.iter().map(|member| {
                                        let pid = member.pid;
                                        let label = member.name.clone();
                                        observed(
                                            div().id(SharedString::from(format!(
                                                "detail-member-{pid}"
                                            ))),
                                        )
                                        .aria_label(label.clone())
                                        .role(Role::Button)
                                        .flex()
                                        .items_center()
                                        .h(px(22.))
                                        .px(px(10.))
                                        .gap(px(8.))
                                        .text_size(px(11.))
                                        .cursor_pointer()
                                        .hover(|d| d.bg(rgb(RAISED)))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.open_member(pid);
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .truncate()
                                                .text_color(rgb(TEXT))
                                                .child(label),
                                        )
                                        .child(
                                            div()
                                                .w(px(52.))
                                                .text_right()
                                                .font_family(MONO)
                                                .text_color(rgb(MUTED))
                                                .child(pid.to_string()),
                                        )
                                        .child(
                                            div()
                                                .w(px(52.))
                                                .text_right()
                                                .font_family(MONO)
                                                .text_color(rgb(MUTED))
                                                .child(member.cpu.map_or("—".into(), |cpu| {
                                                    format!("{cpu:.1}")
                                                })),
                                        )
                                    })),
                            )
                        }),
                ),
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
                s.set_apps(false, cx);
                cx.notify();
            }))
            .on_action(cx.listener(|s, _: &Apps, _, cx| {
                s.set_apps(true, cx);
                cx.notify();
            }))
            .on_action(cx.listener(|s, _: &Dismiss, w, cx| {
                if s.interval_menu || s.view_menu {
                    s.interval_menu = false;
                    s.view_menu = false;
                } else {
                    s.detail = None;
                }
                s.focus.focus(w, cx);
                cx.notify();
            }))
            .child(self.toolbar(cx))
            .when(self.show_charts && self.layout.any_panel(), |d| {
                d.child(self.resources())
            })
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
            .when(self.view_menu, |d| d.child(self.view_popup(cx)))
            .children(self.detail_sheet(cx))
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
        .gap(px(6.))
        .h(px(26.))
        .px(px(8.))
        .rounded(px(5.))
        .text_size(px(11.))
        .text_color(rgb(if selected { TEXT } else { MUTED }))
        .cursor_pointer()
        .bg(rgb(if selected { ACCENT_SOFT } else { PANEL }))
        .border_1()
        .border_color(rgb(if selected { ACCENT } else { SUBTLE }))
        .hover(|d| d.text_color(rgb(TEXT)))
        .tooltip(move |w, cx| Tooltip::new(tooltip.clone()).build(w, cx))
}
/// A flat choice inside a segmented well or a menu; only the chosen one is raised.
fn segment(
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
        .h(px(22.))
        .px(px(11.))
        .rounded(px(4.))
        .text_size(px(11.))
        .text_color(rgb(if selected { TEXT } else { MUTED }))
        .cursor_pointer()
        .when(selected, |d| d.bg(rgb(RAISED)))
        .hover(|d| d.text_color(rgb(TEXT)))
        .tooltip(move |w, cx| Tooltip::new(tooltip.clone()).build(w, cx))
}
/// GPUI Component draws the search field and tooltips from its theme.
fn apply_theme(cx: &mut App) {
    let theme = Theme::global_mut(cx);
    theme.foreground = rgb(TEXT).into();
    theme.muted_foreground = rgb(FAINT).into();
    theme.border = rgb(BORDER).into();
    theme.caret = rgb(TEXT).into();
    theme.selection = rgb(ACCENT_SOFT).into();
    theme.popover = rgb(PANEL).into();
    theme.popover_foreground = rgb(TEXT).into();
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
/// Adds a member's value to its app's total. One unknown member makes the total unknown,
/// because a sum of the readable members would pass for the whole app.
/// Whether to show a marked partial total instead is open in issue #10.
fn app_total<T: std::ops::Add<Output = T>>(total: Option<T>, value: Option<T>) -> Option<T> {
    total.zip(value).map(|(total, value)| total + value)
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
fn chart(values: &VecDeque<f32>, color: u32, fill: f32, max: f32, height: f32) -> Div {
    div().h(px(height)).w_full().bg(rgb(PLOT)).child(sparkline(
        values.iter().copied().collect(),
        color,
        fill,
        max,
    ))
}
fn detail_plot(
    id: &'static str,
    label: &'static str,
    values: Option<&VecDeque<f32>>,
    color: u32,
    max_value: f32,
) -> gpui_kit::base::ObservedElement<Stateful<Div>> {
    observed(div().id(id))
        .aria_label(label)
        .flex()
        .flex_col()
        .gap(px(2.))
        .flex_1()
        .min_h_0()
        .child(div().text_size(px(10.)).text_color(rgb(MUTED)).child(label))
        .child(
            div()
                .flex_1()
                .min_h(px(28.))
                .bg(rgb(PLOT))
                .when_some(values, |d, samples| {
                    d.child(sparkline(
                        samples.iter().copied().collect(),
                        color,
                        WASH,
                        max_value,
                    ))
                }),
        )
}
fn history_cell(values: Option<&VecDeque<f32>>, color: u32, fill: f32, max: f32) -> Div {
    div()
        .flex()
        .justify_center()
        .w(px(95.))
        .flex_shrink_0()
        .child(
            div()
                .w(px(45.))
                .h(px(12.))
                .bg(rgb(CELL))
                .when_some(values, |d, v| {
                    d.child(sparkline(v.iter().copied().collect(), color, fill, max))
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
                .h(px(18.))
                .text_color(rgb(MUTED))
                .child(title)
                .child(div().font_family(MONO).text_color(rgb(TEXT)).child(value)),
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
        .child(chart(top, a, WASH, max(top), 24.))
        .child(chart(bottom, b, WASH, max(bottom), 24.))
        .child(
            div()
                .absolute()
                .top(px(2.))
                .left(px(5.))
                .text_size(px(9.))
                .font_family(MONO)
                .text_color(rgb(MUTED))
                .child(top_label),
        )
        .child(
            div()
                .absolute()
                .top(px(28.))
                .left(px(5.))
                .text_size(px(9.))
                .font_family(MONO)
                .text_color(rgb(MUTED))
                .child(bottom_label),
        )
}
