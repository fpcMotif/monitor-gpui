use std::collections::VecDeque;

use rune::shape::Shape;
use rune::tok::{Family, TextStyle};
use rune::{
    Align, Color, Cx, El, GrowthSpec, Icon, ScrollSpec, Side, canvas_with, col, el, icon, row, text,
};
use rune_kit::{Kit, TextInput};

use crate::metrics::Process;
use crate::model::{
    self, Detail, History, INTERVALS, Layout, Row, SLOTS, Sort, bytes, ceiling, rate,
};
use crate::state::{Menu, State};

pub const SEARCH: &str = "search";
const DASH: &str = "—";
const CPU_FILL: f32 = 0.8;
const WASH: f32 = 0.24;
const ROW_H: f32 = 28.0;

struct Tokens {
    bg: Color,
    panel: Color,
    raised: Color,
    cell: Color,
    plot: Color,
    border: Color,
    subtle: Color,
    text: Color,
    muted: Color,
    faint: Color,
    accent: Color,
    accent_soft: Color,
    amber: Color,
    rose: Color,
    slate: Color,
    sage: Color,
    mauve: Color,
    blue: Color,
    coral: Color,
}

fn rgb(hex: u32) -> Color {
    let channel = |shift: u32| rune::color::srgb_decode(((hex >> shift) & 0xff) as f32 / 255.0);
    Color {
        r: channel(16),
        g: channel(8),
        b: channel(0),
        a: 1.0,
    }
}

fn tokens() -> Tokens {
    Tokens {
        bg: rgb(0x1c1c20),
        panel: rgb(0x232328),
        raised: rgb(0x27272c),
        cell: rgb(0x242428),
        plot: rgb(0x2c2c30),
        border: rgb(0x323236),
        subtle: rgb(0x2c2c30),
        text: rgb(0xd5d6e0),
        muted: rgb(0x7e7f8a),
        faint: rgb(0x595962),
        accent: rgb(0x7478c6),
        accent_soft: rgb(0x3e3e67),
        amber: rgb(0xca9437),
        rose: rgb(0xa9778f),
        slate: rgb(0x515764),
        sage: rgb(0x8da69f),
        mauve: rgb(0xa388a1),
        blue: rgb(0x8499c0),
        coral: rgb(0xb17173),
    }
}

const UI: TextStyle = TextStyle::new(12.0, 400.0);
const SMALL: TextStyle = TextStyle::new(11.0, 400.0);
const TINY: TextStyle = TextStyle::new(10.0, 400.0);
const MONO: TextStyle = TextStyle::new(11.0, 400.0).family(Family::SystemMono);
const MONO_UI: TextStyle = TextStyle::new(12.0, 400.0).family(Family::SystemMono);
const MONO_TINY: TextStyle = TextStyle::new(9.0, 400.0).family(Family::SystemMono);

macro_rules! lucide {
    ($name:ident, $file:literal) => {
        static $name: Icon = Icon::svg($file, include_str!(concat!("../icons/", $file, ".svg")));
    };
}
lucide!(PLAY, "play");
lucide!(PAUSE, "pause");
lucide!(GAUGE, "gauge");
lucide!(CLOCK, "clock-3");
lucide!(CHEVRON_DOWN, "chevron-down");
lucide!(CHEVRON_UP, "chevron-up");
lucide!(SEARCH_ICON, "search");
lucide!(APP_WINDOW, "app-window");
lucide!(TERMINAL, "terminal");

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = tokens();
    let mut root = col()
        .key("monitor")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(t.bg)
        .child(toolbar(s, &t, cx.titlebar_inset()));
    if s.show_charts && s.layout.any_panel() {
        root = root.child(resources(s, &t));
    }
    root = root
        .child(headers(s, &t))
        .child(body(s, &t))
        .child(footer(s, &t));
    match s.menu {
        Some(Menu::Interval) => root = root.child(interval_menu(s, &t)),
        Some(Menu::View) => root = root.child(view_menu(&t)),
        None => {}
    }
    if let Some(sheet) = detail_sheet(s, &t) {
        root = root.child(sheet);
    }
    root
}

fn button(t: &Tokens, key: &str, label: impl Into<String>, selected: bool) -> El {
    let label = label.into();
    row()
        .key(key)
        .label(label.clone())
        .help(label)
        .role("button")
        .h(26.0)
        .px(8.0)
        .gap(6.0)
        .center()
        .radius(5.0)
        .fill(if selected { t.accent_soft } else { t.panel })
        .border(1.0, if selected { t.accent } else { t.subtle })
}

fn segment(t: &Tokens, key: &str, label: impl Into<String>, selected: bool) -> El {
    let label = label.into();
    let base = row()
        .key(key)
        .label(label.clone())
        .help(label)
        .role("button")
        .h(22.0)
        .px(11.0)
        .center_y()
        .radius(4.0)
        .hover_fill(t.raised);
    if selected { base.fill(t.raised) } else { base }
}

fn caption(value: impl Into<String>, color: Color) -> El {
    text(value.into()).font(SMALL).color(color)
}

fn glyph(i: &'static Icon, size: f32, color: Color) -> El {
    icon(i, size).color(color)
}

fn toolbar(s: &State, t: &Tokens, inset: f32) -> El {
    let pages = row()
        .padding(1.0)
        .radius(5.0)
        .border(1.0, t.subtle)
        .fill(t.bg)
        .child(
            segment(t, "processes", "Show processes", !s.apps)
                .child(caption("Processes", if s.apps { t.muted } else { t.text }))
                .on_press(|s: &mut State| s.set_apps(false)),
        )
        .child(
            segment(t, "apps", "Show apps", s.apps)
                .child(caption("Apps", if s.apps { t.text } else { t.muted }))
                .on_press(|s: &mut State| s.set_apps(true)),
        );
    let pause_label = if s.paused {
        "Resume updates"
    } else {
        "Pause updates"
    };
    let pause = button(t, "pause-toolbar", pause_label, s.paused)
        .child(glyph(
            if s.paused { &PLAY } else { &PAUSE },
            13.0,
            if s.paused { t.text } else { t.faint },
        ))
        .child(caption(
            if s.paused { "Resume" } else { "Pause" },
            if s.paused { t.text } else { t.muted },
        ))
        .on_press(|s: &mut State| s.toggle_pause());
    let charts = button(t, "charts", "Toggle resource charts", s.show_charts)
        .w(28.0)
        .px(0.0)
        .child(glyph(
            &GAUGE,
            13.0,
            if s.show_charts { t.text } else { t.faint },
        ))
        .on_press(|s: &mut State| s.show_charts = !s.show_charts);
    let interval = button(
        t,
        "interval",
        format!("Refresh every {} seconds", s.interval),
        s.menu == Some(Menu::Interval),
    )
    .fill(t.bg)
    .child(glyph(&CLOCK, 13.0, t.faint))
    .child(caption(format!("{}s", s.interval), t.text))
    .child(glyph(&CHEVRON_DOWN, 13.0, t.faint))
    .on_press(|s: &mut State| s.toggle_menu(Menu::Interval));
    let view = button(
        t,
        "view",
        "Choose dashboard view",
        s.menu == Some(Menu::View),
    )
    .child(caption(
        "View",
        if s.menu == Some(Menu::View) {
            t.text
        } else {
            t.muted
        },
    ))
    .child(glyph(&CHEVRON_DOWN, 13.0, t.faint))
    .on_press(|s: &mut State| s.toggle_menu(Menu::View));
    let mut kit = Kit::neutral(true);
    kit.c.text_base = t.text;
    kit.c.text_muted = t.faint;
    let search = TextInput::new(&s.search)
        .placeholder("Search")
        .label("Search")
        .plain()
        .leading_icon(&SEARCH_ICON);
    let search = if s.search.text.is_empty() {
        search
    } else {
        search.clear_button()
    };
    let search = search
        .select_all_on_focus(true)
        .text_style(UI)
        .height(24.0)
        .on_edit(|s: &mut State| &mut s.search)
        .on_change(|s: &mut State, _| s.rebuild())
        .build(&kit)
        .key(SEARCH)
        .grow(1.0);
    let field = row()
        .key("search-box")
        .w(260.0)
        .h(26.0)
        .px(6.0)
        .center_y()
        .radius(5.0)
        .border(1.0, t.border)
        .fill(t.bg)
        .child(search);
    row()
        .key("toolbar")
        .w_full()
        .h(38.0)
        .pl(inset.max(10.0))
        .pr(10.0)
        .gap(8.0)
        .center_y()
        .fill(t.panel)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
        .child(pages)
        .child(pause)
        .child(charts)
        .child(interval)
        .child(view)
        .child(el().grow(1.0))
        .child(field)
}

fn sparkline(values: &VecDeque<f32>, color: Color, fill: f32, max: f32) -> El {
    let values: Vec<f32> = values.iter().copied().collect();
    canvas_with(move |[width, height], _| {
        let values = &values[values.len().saturating_sub(SLOTS)..];
        if values.is_empty() || width <= 0.0 || height <= 0.0 {
            return Shape::new();
        }
        let top = max.max(1.0);
        let slot = width / SLOTS as f32;
        let first_slot = SLOTS - values.len();
        let at = |i: usize| {
            [
                slot * ((first_slot + i) as f32 + 0.5),
                height * (1.0 - values[i].clamp(0.0, top) / top),
            ]
        };
        let points: Vec<[f32; 2]> = (0..values.len()).map(at).collect();
        let (first, last) = (points[0], points[points.len() - 1]);
        let mut shape = Shape::new();
        if fill > 0.0 {
            let mut area = Vec::with_capacity(points.len() + 2);
            area.push([first[0] - slot * 0.5, height]);
            area.extend_from_slice(&points);
            area.push([last[0] + slot * 0.5, height]);
            shape = shape.fill(area, color.alpha(fill));
        }
        let line = if points.len() == 1 {
            vec![[first[0] - 0.5, first[1]], [first[0] + 0.5, first[1]]]
        } else {
            points
        };
        shape.stroke(line, 1.0, color)
    })
    .w_full()
    .h_full()
}

fn chart(t: &Tokens, values: &VecDeque<f32>, color: Color, fill: f32, max: f32, height: f32) -> El {
    el().w_full()
        .h(height)
        .fill(t.plot)
        .child(sparkline(values, color, fill, max))
}

fn panel(t: &Tokens, key: &str, title: &str, value: String) -> El {
    let head = row()
        .h(18.0)
        .w_full()
        .justify_between()
        .center_y()
        .child(caption(title, t.muted).font(UI))
        .child(text(value).font(MONO_UI).color(t.text));
    col()
        .key(key)
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .px(14.0)
        .py(6.0)
        .border_sides([0.0, 1.0, 0.0, 0.0], t.border)
        .child(head)
}

fn split_chart(
    t: &Tokens,
    top: &VecDeque<f32>,
    bottom: &VecDeque<f32>,
    colors: (Color, Color),
    labels: (&str, &str),
) -> El {
    let tag = |label: &str, y: f32| {
        text(label.to_owned())
            .font(MONO_TINY)
            .color(t.muted)
            .absolute(5.0, y)
    };
    col()
        .w_full()
        .gap(2.0)
        .child(chart(t, top, colors.0, WASH, ceiling(top), 24.0))
        .child(chart(t, bottom, colors.1, WASH, ceiling(bottom), 24.0))
        .child(tag(labels.0, 2.0))
        .child(tag(labels.1, 28.0))
}

fn resources(s: &State, t: &Tokens) -> El {
    let snap = &s.snapshot;
    let tr = &s.trends;
    let mut strip = row()
        .key("resource-strip")
        .w_full()
        .h(82.0)
        .fill(t.panel)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.border);
    if s.layout.cpu {
        strip = strip.child(
            panel(t, "panel-cpu", "CPU", format!("{:.0}%", snap.cpu))
                .child(chart(t, &tr.cpu, t.amber, CPU_FILL, 100.0, 50.0)),
        );
    }
    if s.layout.memory {
        let used = if snap.total_memory > 0 {
            snap.used_memory as f32 / snap.total_memory as f32
        } else {
            0.0
        };
        let bar = row()
            .w_full()
            .h(5.0)
            .mt(4.0)
            .gap(1.0)
            .fill(t.bg)
            .child(el().h_full().w_frac(used).fill(t.rose))
            .child(el().h_full().grow(1.0).fill(t.slate));
        strip = strip.child(
            panel(t, "panel-memory", "Memory", bytes(snap.used_memory))
                .child(chart(t, &tr.memory, t.rose, WASH, snap.total_memory as f32, 39.0).mt(2.0))
                .child(bar),
        );
    }
    if s.layout.disk {
        strip = strip.child(
            panel(
                t,
                "panel-disk",
                "Disk",
                rate(snap.disk_read_per_sec + snap.disk_write_per_sec),
            )
            .child(split_chart(
                t,
                &tr.disk_read,
                &tr.disk_write,
                (t.sage, t.mauve),
                ("R", "W"),
            )),
        );
    }
    if s.layout.network {
        strip = strip.child(
            panel(
                t,
                "panel-network",
                "Network",
                rate(snap.network_rx_per_sec + snap.network_tx_per_sec),
            )
            .child(split_chart(
                t,
                &tr.network_rx,
                &tr.network_tx,
                (t.blue, t.coral),
                ("R", "S"),
            )),
        );
    }
    strip
}

fn cell(t: &Tokens, value: impl Into<String>, width: f32) -> El {
    text(value.into())
        .font(SMALL)
        .color(t.muted)
        .w(width)
        .px(8.0)
}

fn header(s: &State, t: &Tokens, key: &str, label: &str, width: f32, sort: Sort) -> El {
    let mut head = row()
        .key(key)
        .label(label.to_owned())
        .role("button")
        .w(width)
        .h_full()
        .pr(10.0)
        .gap(3.0)
        .center_y()
        .justify_end()
        .child(caption(label, t.muted));
    if s.sort == sort {
        head = head.child(glyph(
            if s.descending {
                &CHEVRON_DOWN
            } else {
                &CHEVRON_UP
            },
            11.0,
            t.muted,
        ));
    }
    head.on_press(move |s: &mut State| s.choose_sort(sort))
}

fn headers(s: &State, t: &Tokens) -> El {
    let l = s.layout;
    let name = row()
        .key("sort-name")
        .label(if s.apps { "App" } else { "Process" })
        .role("button")
        .grow(1.0)
        .min_w(130.0)
        .h_full()
        .pl(12.0)
        .center_y()
        .child(caption(if s.apps { "App" } else { "Process" }, t.muted))
        .on_press(|s: &mut State| s.choose_sort(Sort::Name));
    let mut heads = row()
        .key("headers")
        .w_full()
        .h(26.0)
        .center_y()
        .fill(t.panel)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.subtle)
        .child(name);
    if l.cpu_column {
        heads = heads
            .child(header(s, t, "sort-cpu", "% CPU", 76.0, Sort::Cpu))
            .child(cell(t, "CPU history", 95.0).align(Align::Center));
    }
    if l.memory_column {
        heads = heads
            .child(header(s, t, "sort-memory", "RAM", 95.0, Sort::Memory))
            .child(cell(t, "RAM history", 95.0).align(Align::Center));
    }
    if l.threads {
        heads = heads.child(header(s, t, "sort-threads", "Thr", 55.0, Sort::Threads));
    }
    if l.pid {
        heads = heads.child(header(
            s,
            t,
            "sort-pid",
            if s.apps { "Procs" } else { "PID" },
            72.0,
            Sort::Pid,
        ));
    }
    if l.user {
        heads = heads.child(cell(t, "User", 96.0));
    }
    heads
}

fn history_cell(
    t: &Tokens,
    values: Option<&VecDeque<f32>>,
    color: Color,
    fill: f32,
    max: f32,
) -> El {
    let mut plot = el().w(45.0).h(12.0).fill(t.cell);
    if let Some(values) = values {
        plot = plot.child(sparkline(values, color, fill, max));
    }
    row().w(95.0).h_full().center().child(plot)
}

fn process_row(s: &State, i: usize) -> El {
    let t = tokens();
    let row_data: &Row = &s.rows[i];
    let p: &Process = &row_data.process;
    let pid = p.pid;
    let detail = Detail::of(row_data, s.apps);
    let selected = s.detail.as_ref() == Some(&detail);
    let tone = if selected { t.text } else { t.muted };
    let history: Option<&History> = if s.apps {
        s.trends.apps.get(&p.name)
    } else {
        s.trends.processes.get(&(pid, p.start_time))
    };
    let badge = row()
        .size(14.0, 14.0)
        .radius(3.0)
        .fill(t.faint)
        .center()
        .child(glyph(
            if p.app.is_some() {
                &APP_WINDOW
            } else {
                &TERMINAL
            },
            11.0,
            t.text,
        ));
    let name = row()
        .grow(1.0)
        .min_w(130.0)
        .h_full()
        .pl(12.0)
        .gap(9.0)
        .center_y()
        .child(badge)
        .child(text(p.name.clone()).font(UI).color(t.text).truncate());
    let mut line = row()
        .label(p.name.clone())
        .h(ROW_H)
        .w_full()
        .center_y()
        .hover_fill(t.raised)
        .child(name)
        .on_press(move |s: &mut State| s.toggle_detail(detail.clone()));
    if selected {
        line = line.fill(t.accent_soft);
    }
    let l: Layout = s.layout;
    if l.cpu_column {
        let cpu = p.cpu.map_or(DASH.to_owned(), |cpu| format!("{cpu:.1}"));
        line = line
            .child(value(format!("cpu-{pid}"), cpu, 76.0, tone))
            .child(history_cell(
                &t,
                history.map(|h| &h.cpu),
                t.blue,
                0.0,
                100.0,
            ));
    }
    if l.memory_column {
        let memory = p.memory.map_or(DASH.to_owned(), bytes);
        let max = history.map_or(1.0, |h| ceiling(&h.memory));
        line = line
            .child(value(format!("memory-{pid}"), memory, 95.0, tone))
            .child(history_cell(
                &t,
                history.map(|h| &h.memory),
                t.rose,
                WASH,
                max,
            ));
    }
    if l.threads {
        line = line.child(value(
            format!("threads-{pid}"),
            p.threads.map_or(DASH.to_owned(), |n| n.to_string()),
            55.0,
            tone,
        ));
    }
    if l.pid {
        let shown = if s.apps { row_data.count } else { pid as usize };
        line = line.child(value(format!("pid-{pid}"), shown.to_string(), 72.0, tone));
    }
    if l.user {
        line = line.child(
            text(p.user.clone())
                .font(MONO)
                .color(tone)
                .w(96.0)
                .px(8.0)
                .truncate(),
        );
    }
    line
}

fn value(key: String, shown: String, width: f32, color: Color) -> El {
    text(shown)
        .key(key)
        .font(MONO)
        .color(color)
        .w(width)
        .pr(10.0)
        .align(Align::End)
}

fn body(s: &State, t: &Tokens) -> El {
    if s.rows.is_empty() {
        let message = if s.snapshot.total_memory == 0 {
            "Collecting system metrics…"
        } else {
            "No matching processes"
        };
        return col()
            .key("empty")
            .label(message)
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .center()
            .child(caption(message, t.muted).font(UI));
    }
    col()
        .key("process-list")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .scroll(ScrollSpec::default())
        .child(
            col()
                .key("rows")
                .w_full()
                .growth(GrowthSpec::default())
                .virtual_rows(
                    s.rows.len(),
                    ROW_H,
                    |s: &State, i| format!("row-{}", s.rows[i].process.pid).into(),
                    process_row,
                ),
        )
}

fn footer(s: &State, t: &Tokens) -> El {
    let snap = &s.snapshot;
    let status = format!(
        "{}System {:.1}% · {} cores · up {}h {}m · {}s window{}",
        if s.paused { "Paused · " } else { "" },
        snap.cpu,
        snap.cores,
        snap.uptime / 3600,
        (snap.uptime / 60) % 60,
        60.0 * s.interval,
        if s.fixture { " · Fixture" } else { "" }
    );
    let count = format!(
        "{} {}",
        s.rows.len(),
        if s.apps { "apps" } else { "processes" }
    );
    row()
        .key("footer")
        .w_full()
        .h(30.0)
        .px(12.0)
        .center_y()
        .justify_between()
        .fill(t.panel)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.border)
        .child(text(count).font(UI).color(t.text))
        .child(
            text(status.clone())
                .key("status")
                .label(status)
                .font(MONO)
                .color(t.faint),
        )
}

fn popup(t: &Tokens, key: &str, anchor: &str, width: f32) -> El {
    col()
        .key(key)
        .anchored(anchor, Side::Bottom, Align::Start, 4.0)
        .w(width)
        .padding(4.0)
        .radius(6.0)
        .border(1.0, t.border)
        .fill(t.panel)
        .shadow(6.0, 16.0, Color::BLACK.alpha(0.35))
}

fn interval_menu(s: &State, t: &Tokens) -> El {
    let mut menu = popup(t, "interval-menu", "interval", 175.0);
    for seconds in INTERVALS {
        let chosen = s.interval == seconds;
        let mark = if chosen { "✓" } else { "  " };
        menu = menu.child(
            segment(
                t,
                &format!("rate-{seconds}"),
                format!("Refresh every {seconds} seconds"),
                chosen,
            )
            .w_full()
            .child(caption(
                format!("{mark} {seconds} seconds"),
                if chosen { t.text } else { t.muted },
            ))
            .on_press(move |s: &mut State| s.set_interval(seconds)),
        );
    }
    let pause_label = if s.paused {
        "Resume updates"
    } else {
        "Pause updates"
    };
    menu.child(el().w_full().h(1.0).my(4.0).fill(t.border))
        .child(
            segment(t, "pause", pause_label, s.paused)
                .w_full()
                .child(caption(
                    pause_label,
                    if s.paused { t.text } else { t.muted },
                ))
                .on_press(|s: &mut State| s.toggle_pause()),
        )
}

fn view_menu(t: &Tokens) -> El {
    let mut menu = popup(t, "view-menu", "view", 168.0);
    for (key, label, layout) in Layout::PRESETS {
        menu = menu.child(
            segment(t, key, label, false)
                .w_full()
                .child(caption(label, t.muted))
                .on_press(move |s: &mut State| s.apply_layout(layout)),
        );
    }
    menu
}

fn detail_plot(
    t: &Tokens,
    key: &str,
    label: &str,
    values: Option<&VecDeque<f32>>,
    color: Color,
    max: f32,
) -> El {
    let mut plot = el().w_full().grow(1.0).min_h(28.0).fill(t.plot);
    if let Some(values) = values {
        plot = plot.child(sparkline(values, color, WASH, max));
    }
    col()
        .key(key)
        .label(label.to_owned())
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .gap(2.0)
        .child(text(label.to_owned()).font(TINY).color(t.muted))
        .child(plot)
}

fn total<T: std::ops::Add<Output = T> + Copy>(
    members: &[&Process],
    zero: T,
    pick: impl Fn(&Process) -> Option<T>,
) -> Option<T> {
    members
        .iter()
        .map(|p| pick(p))
        .fold(Some(zero), model::app_total)
}

struct Sheet<'a> {
    name: String,
    count: Option<usize>,
    facts: Vec<(&'static str, &'static str, String)>,
    history: Option<&'a History>,
    members: Vec<&'a Process>,
}

fn sheet(s: &State) -> Option<Sheet<'_>> {
    let percent = |cpu: Option<f32>| cpu.map_or(DASH.to_owned(), |cpu| format!("{cpu:.1}%"));
    let (name, count, facts, history, members) = match s.detail.as_ref()? {
        Detail::Process { pid, start } => {
            let p = s
                .snapshot
                .processes
                .iter()
                .find(|p| p.pid == *pid && p.start_time == *start)?;
            let facts = vec![
                ("detail-pid", "PID", p.pid.to_string()),
                (
                    "detail-parent",
                    "Parent",
                    p.parent.map_or(DASH.to_owned(), |pid| pid.to_string()),
                ),
                (
                    "detail-app",
                    "App",
                    p.app.clone().unwrap_or_else(|| DASH.to_owned()),
                ),
                ("detail-user", "User", p.user.clone()),
                (
                    "detail-threads",
                    "Threads",
                    p.threads.map_or(DASH.to_owned(), |n| n.to_string()),
                ),
                ("detail-cpu", "CPU", percent(p.cpu)),
                (
                    "detail-memory",
                    "Memory",
                    p.memory.map_or(DASH.to_owned(), bytes),
                ),
            ];
            (
                p.name.clone(),
                None,
                facts,
                s.trends.processes.get(&(*pid, *start)),
                Vec::new(),
            )
        }
        Detail::App { name } => {
            let members: Vec<&Process> = s
                .snapshot
                .processes
                .iter()
                .filter(|p| p.app.as_deref() == Some(name))
                .collect();
            if members.is_empty() {
                return None;
            }
            let facts = vec![
                (
                    "detail-cpu",
                    "CPU",
                    percent(total(&members, 0.0, |p| p.cpu)),
                ),
                (
                    "detail-memory",
                    "Memory",
                    total(&members, 0, |p| p.memory).map_or(DASH.to_owned(), bytes),
                ),
                (
                    "detail-threads",
                    "Threads",
                    total(&members, 0, |p| p.threads).map_or(DASH.to_owned(), |n| n.to_string()),
                ),
            ];
            (
                name.clone(),
                Some(members.len()),
                facts,
                s.trends.apps.get(name),
                members,
            )
        }
    };
    Some(Sheet {
        name,
        count,
        facts,
        history,
        members,
    })
}

fn detail_sheet(s: &State, t: &Tokens) -> Option<El> {
    let Sheet {
        name,
        count,
        facts,
        history,
        members,
    } = sheet(s)?;
    let mut title = row().gap(8.0).center_y().min_w(0.0).child(
        text(name.clone())
            .key("detail-name")
            .label(name.clone())
            .font(UI)
            .color(t.text)
            .truncate(),
    );
    if let Some(count) = count {
        let label = format!("{count} processes");
        title = title.child(
            text(label.clone())
                .key("detail-count")
                .label(label)
                .font(SMALL)
                .color(t.muted),
        );
    }
    let close = row()
        .key("detail-close")
        .label("Close detail")
        .role("button")
        .size(20.0, 20.0)
        .radius(4.0)
        .center()
        .hover_fill(t.raised)
        .child(text("×").font(UI).color(t.muted))
        .on_press(|s: &mut State| s.detail = None);
    let head = row()
        .w_full()
        .h(28.0)
        .px(12.0)
        .center_y()
        .justify_between()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.subtle)
        .child(title)
        .child(close);
    let mut fact_list = col().w(280.0).px(12.0).py(8.0).gap(2.0);
    for (key, label, value) in facts {
        fact_list = fact_list.child(
            row()
                .key(key)
                .label(value.clone())
                .w_full()
                .h(18.0)
                .center_y()
                .justify_between()
                .child(caption(label, t.muted))
                .child(text(value).font(MONO).color(t.text)),
        );
    }
    let plots = col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .px(12.0)
        .py(8.0)
        .gap(6.0)
        .child(detail_plot(
            t,
            "detail-cpu-history",
            "CPU",
            history.map(|h| &h.cpu),
            t.amber,
            100.0,
        ))
        .child(detail_plot(
            t,
            "detail-memory-history",
            "Memory",
            history.map(|h| &h.memory),
            t.rose,
            history.map_or(1.0, |h| ceiling(&h.memory)),
        ));
    let mut content = row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(fact_list)
        .child(plots);
    if !members.is_empty() {
        let mut list = col()
            .w(320.0)
            .h_full()
            .py(4.0)
            .clip_soft(0.0)
            .border_sides([0.0, 0.0, 0.0, 1.0], t.subtle);
        for member in members {
            let pid = member.pid;
            list = list.child(
                row()
                    .key(format!("detail-member-{pid}"))
                    .label(member.name.clone())
                    .role("button")
                    .w_full()
                    .h(22.0)
                    .px(10.0)
                    .gap(8.0)
                    .center_y()
                    .hover_fill(t.raised)
                    .child(
                        text(member.name.clone())
                            .font(SMALL)
                            .color(t.text)
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate(),
                    )
                    .child(
                        text(pid.to_string())
                            .font(MONO)
                            .color(t.muted)
                            .w(52.0)
                            .align(Align::End),
                    )
                    .child(
                        text(
                            member
                                .cpu
                                .map_or(DASH.to_owned(), |cpu| format!("{cpu:.1}")),
                        )
                        .font(MONO)
                        .color(t.muted)
                        .w(52.0)
                        .align(Align::End),
                    )
                    .on_press(move |s: &mut State| s.open_member(pid)),
            );
        }
        content = content.child(list);
    }
    Some(
        col()
            .key("detail")
            .label(name)
            .pin(Some(0.0), None, Some(0.0), Some(30.0))
            .h(196.0)
            .fill(t.panel)
            .border_sides([1.0, 0.0, 0.0, 0.0], t.border)
            .shadow(-4.0, 16.0, Color::BLACK.alpha(0.35))
            .child(head)
            .child(content),
    )
}
