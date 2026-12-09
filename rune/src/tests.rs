use rune::{ElementInfo, Env, Key, KeyEvent, Mods, Runtime};

use crate::model::Sort;
use crate::state::State;

const UNREADABLE: [&str; 2] = ["row-302", "row-402"];
const READABLE: [&str; 6] = [
    "row-1", "row-101", "row-102", "row-201", "row-301", "row-401",
];
const FRAME: f64 = 1.0 / 60.0;

struct Ui(Runtime<State>);

fn fixture() -> Ui {
    let mut rt = crate::app("Monitor Rune", State::fixture)
        .headless_runtime((1000.0, 680.0), Env::new(true, 1.0));
    rt.frame(0.0);
    let mut ui = Ui(rt);
    ui.settle();
    ui
}

impl Ui {
    fn settle(&mut self) {
        self.0.settle_all();
        self.0.frame(FRAME);
    }

    fn click(&mut self, key: &str) {
        self.0.click(key);
        self.settle();
    }

    fn press(&mut self, key: Key, mods: Mods) {
        self.0.key(KeyEvent { key, mods });
        self.settle();
    }

    fn type_text(&mut self, text: &str) {
        self.press(Key::Text(text.to_owned()), Mods::default());
    }

    fn element(&self, key: &str) -> Option<ElementInfo> {
        self.0
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
    }

    fn shown(&self, key: &str) -> bool {
        self.element(key).is_some()
    }

    fn label(&self, key: &str) -> String {
        let e = self
            .element(key)
            .unwrap_or_else(|| panic!("{key} is not shown"));
        e.label
            .or(e.text)
            .unwrap_or_else(|| panic!("{key} has no label"))
    }

    fn top(&self, key: &str) -> f32 {
        self.element(key)
            .unwrap_or_else(|| panic!("{key} is not shown"))
            .rect[1]
    }

    fn assert_below(&self, below: &[&str], above: &[&str], order: &str) {
        for low in below {
            for high in above {
                assert!(
                    self.top(low) > self.top(high),
                    "{order}: {low} must sort below {high}"
                );
            }
        }
    }
}

fn cmd(c: char) -> (Key, Mods) {
    (
        Key::Command(c),
        Mods {
            cmd: true,
            ..Mods::default()
        },
    )
}

#[test]
fn search_filters_processes_and_shows_empty_state() {
    let mut ui = fixture();
    assert_eq!(ui.label("row-101"), "Atlas");
    assert_eq!(ui.label("row-201"), "Terminal");
    ui.click("search");
    ui.type_text("atlas");
    assert!(ui.shown("row-101"));
    assert!(!ui.shown("row-201"));
    ui.type_text("nomatch");
    assert_eq!(ui.label("empty"), "No matching processes");
}

#[test]
fn apps_groups_helpers_and_processes_restores_rows() {
    let mut ui = fixture();
    ui.click("apps");
    assert_eq!(ui.label("row-101"), "Atlas");
    assert_eq!(ui.label("cpu-101"), "50.0");
    assert!(!ui.shown("row-102"));
    assert!(!ui.shown("row-1"));
    ui.click("processes");
    assert!(ui.shown("row-102"));
    assert!(ui.shown("row-1"));
}

#[test]
fn cpu_sort_reverses_visible_row_order() {
    let mut ui = fixture();
    assert!(ui.top("row-101") < ui.top("row-201"));
    ui.click("sort-cpu");
    assert!(ui.top("row-101") > ui.top("row-201"));
}

#[test]
fn unreadable_process_shows_dashes_and_measured_zero_shows_zero() {
    let ui = fixture();
    assert_eq!(ui.label("cpu-402"), "—");
    assert_eq!(ui.label("memory-402"), "—");
    assert_eq!(ui.label("cpu-401"), "0.0");
    assert_eq!(ui.label("memory-401"), "20.0 MB");
}

#[test]
fn unreadable_processes_sort_last_in_both_directions() {
    let mut ui = fixture();
    ui.assert_below(&UNREADABLE, &READABLE, "CPU descending");
    ui.click("sort-cpu");
    ui.assert_below(&UNREADABLE, &READABLE, "CPU ascending");
    ui.assert_below(&["row-301"], &["row-401"], "CPU ascending");
    ui.click("sort-memory");
    ui.assert_below(&UNREADABLE, &READABLE, "RAM descending");
    ui.click("sort-memory");
    ui.assert_below(&UNREADABLE, &READABLE, "RAM ascending");
    ui.click("sort-threads");
    ui.assert_below(&UNREADABLE, &READABLE, "threads descending");
    ui.click("sort-threads");
    ui.assert_below(&UNREADABLE, &READABLE, "threads ascending");
}

#[test]
fn app_with_an_unreadable_member_shows_dashes_and_sorts_last() {
    let mut ui = fixture();
    ui.click("apps");
    assert_eq!(ui.label("cpu-301"), "—");
    assert_eq!(ui.label("memory-301"), "—");
    assert_eq!(ui.label("cpu-101"), "50.0");
    ui.assert_below(&["row-301"], &["row-101", "row-201"], "CPU descending");
    ui.click("sort-cpu");
    ui.assert_below(&["row-301"], &["row-101", "row-201"], "CPU ascending");
}

#[test]
fn row_click_opens_detail_and_second_click_closes_it() {
    let mut ui = fixture();
    assert!(!ui.shown("detail"));
    ui.click("row-101");
    assert_eq!(ui.label("detail-name"), "Atlas");
    assert_eq!(ui.label("detail-pid"), "101");
    assert_eq!(ui.label("detail-parent"), "—");
    assert_eq!(ui.label("detail-user"), "demo");
    assert_eq!(ui.label("detail-threads"), "12");
    assert_eq!(ui.label("detail-cpu"), "35.0%");
    assert_eq!(ui.label("detail-memory"), "500.0 MB");
    assert!(ui.shown("detail-cpu-history"));
    ui.click("row-101");
    assert!(!ui.shown("detail"));
    ui.click("row-1");
    assert_eq!(ui.label("detail-name"), "kernel_task");
    assert_eq!(ui.label("detail-app"), "—");
    ui.press(Key::Escape, Mods::default());
    assert!(!ui.shown("detail"));
}

#[test]
fn app_click_lists_member_processes() {
    let mut ui = fixture();
    ui.click("apps");
    ui.click("row-101");
    assert_eq!(ui.label("detail-name"), "Atlas");
    assert_eq!(ui.label("detail-count"), "2 processes");
    assert_eq!(ui.label("detail-member-101"), "Atlas");
    assert_eq!(ui.label("detail-member-102"), "Atlas Helper");
    assert!(!ui.shown("row-102"));
    ui.click("detail-member-102");
    assert_eq!(ui.label("detail-name"), "Atlas Helper");
    assert_eq!(ui.label("detail-parent"), "101");
    ui.click("search");
    ui.type_text("atlas");
    assert_eq!(ui.label("detail-name"), "Atlas Helper");
    ui.click("processes");
    assert!(!ui.shown("detail"));
    assert!(ui.shown("row-102"));
}

#[test]
fn hidden_row_closes_detail() {
    let mut ui = fixture();
    ui.click("row-201");
    assert_eq!(ui.label("detail-name"), "Terminal");
    ui.click("search");
    ui.type_text("nomatch");
    assert_eq!(ui.label("empty"), "No matching processes");
    assert!(!ui.shown("detail"));
}

#[test]
fn view_menu_focuses_memory_and_processes() {
    let mut ui = fixture();
    ui.click("view");
    ui.click("view-memory");
    assert!(ui.shown("panel-memory"));
    assert!(!ui.shown("panel-cpu"));
    assert!(!ui.shown("panel-disk"));
    assert!(ui.shown("sort-memory"));
    assert!(!ui.shown("sort-cpu"));
    assert!(!ui.shown("sort-threads"));
    ui.click("view");
    ui.click("view-processes");
    assert!(ui.shown("sort-memory"));
    assert!(ui.shown("sort-pid"));
    assert!(!ui.shown("resource-strip"));
    ui.click("view");
    ui.click("view-all");
    assert!(ui.shown("panel-cpu"));
    assert!(ui.shown("panel-memory"));
    assert!(ui.shown("sort-cpu"));
    assert!(ui.shown("sort-threads"));
}

#[test]
fn pause_interval_and_charts_controls_change_visible_state() {
    let mut ui = fixture();
    ui.click("interval");
    ui.click("pause");
    assert!(ui.label("status").contains("Paused"));
    ui.click("interval");
    ui.click("rate-2");
    assert_eq!(ui.label("interval"), "Refresh every 2 seconds");
    ui.click("charts");
    assert!(!ui.shown("resource-strip"));
    ui.click("charts");
    assert!(ui.shown("resource-strip"));
}

#[test]
fn keys_search_pause_and_switch_pages() {
    let mut ui = fixture();
    let (key, mods) = cmd('2');
    ui.press(key, mods);
    assert!(!ui.shown("row-102"));
    let (key, mods) = cmd('1');
    ui.press(key, mods);
    assert!(ui.shown("row-102"));
    ui.press(Key::Text(" ".to_owned()), Mods::default());
    assert!(ui.label("status").contains("Paused"));
    let (key, mods) = cmd('f');
    ui.press(key, mods);
    ui.type_text("term");
    assert!(ui.shown("row-201"));
    assert!(!ui.shown("row-101"));
}

#[test]
fn rows_build_only_near_the_viewport() {
    let mut ui = fixture();
    ui.0.update(|s, _| {
        let template = s.snapshot.processes[0].clone();
        s.snapshot.processes = (0..740)
            .map(|i| crate::metrics::Process {
                pid: 10_000 + i,
                start_time: u64::from(i),
                ..template.clone()
            })
            .collect();
        s.choose_sort(Sort::Pid);
        s.choose_sort(Sort::Pid);
    });
    ui.settle();
    assert!(ui.shown("row-10000"));
    assert!(!ui.shown("row-10739"));
    let built =
        ui.0.elements()
            .iter()
            .filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("row-")))
            .count();
    assert!(built < 100, "{built} rows built for a 680 pt window");
}
