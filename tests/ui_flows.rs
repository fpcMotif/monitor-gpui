use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, Window, WindowHandle, px, size};
use monitor_gpui::ui::Monitor;

// Fixture rows macOS refuses to measure without root, and rows it measured.
const UNREADABLE: [&str; 2] = ["row-302", "row-402"];
const READABLE: [&str; 6] = [
    "row-1", "row-101", "row-102", "row-201", "row-301", "row-401",
];

fn fixture(cx: &mut TestAppContext) -> WindowHandle<Monitor> {
    cx.update(gpui_kit::init);
    cx.open_window(size(px(1000.), px(680.)), |window, cx| {
        Monitor::new(true, window, cx)
    })
}

#[gpui_kit::test]
fn search_filters_processes_and_shows_empty_state(cx: &mut TestAppContext) {
    let handle = fixture(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("row-101").label(), Some("Atlas"));
        assert_eq!(window.find("row-201").label(), Some("Terminal"));
        window.click("search", cx);
        window.input("atlas", cx);
    })
    .expect("type search query");
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("row-101").visible());
        assert!(window.try_find("row-201").is_none());
        window.input("nomatch", cx);
    })
    .expect("type unmatched query");
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("empty").label(), Some("No matching processes"));
    })
    .expect("native search flow");
}

#[gpui_kit::test]
fn apps_groups_helpers_and_processes_restores_rows(cx: &mut TestAppContext) {
    let handle = fixture(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("apps", cx);
        assert_eq!(window.find("row-101").label(), Some("Atlas"));
        assert_eq!(window.find("cpu-101").label(), Some("50.0"));
        assert!(window.try_find("row-102").is_none());
        assert!(window.try_find("row-1").is_none());
        window.click("processes", cx);
        assert!(window.find("row-102").visible());
        assert!(window.find("row-1").visible());
    })
    .expect("native grouping flow");
}

#[gpui_kit::test]
fn cpu_sort_reverses_visible_row_order(cx: &mut TestAppContext) {
    let handle = fixture(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("row-101").bounds().top() < window.find("row-201").bounds().top());
        window.click("sort-cpu", cx);
        assert!(window.find("row-101").bounds().top() > window.find("row-201").bounds().top());
    })
    .expect("native sorting flow");
}

fn assert_below(window: &Window, below: &[&'static str], above: &[&'static str], order: &str) {
    for low in below {
        for high in above {
            assert!(
                window.find(*low).bounds().top() > window.find(*high).bounds().top(),
                "{order}: {low} must sort below {high}"
            );
        }
    }
}

#[gpui_kit::test]
fn unreadable_process_shows_dashes_and_measured_zero_shows_zero(cx: &mut TestAppContext) {
    let handle = fixture(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("cpu-402").label(), Some("—"));
        assert_eq!(window.find("memory-402").label(), Some("—"));
        assert_eq!(window.find("cpu-401").label(), Some("0.0"));
        assert_eq!(window.find("memory-401").label(), Some("20.0 MB"));
    })
    .expect("unreadable and idle rows");
}

#[gpui_kit::test]
fn unreadable_processes_sort_last_in_both_directions(cx: &mut TestAppContext) {
    let handle = fixture(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_below(window, &UNREADABLE, &READABLE, "CPU descending");
        window.click("sort-cpu", cx);
        assert_below(window, &UNREADABLE, &READABLE, "CPU ascending");
        // A measured zero is a value: it leads the ascending order.
        assert_below(window, &["row-301"], &["row-401"], "CPU ascending");
        window.click("sort-memory", cx);
        assert_below(window, &UNREADABLE, &READABLE, "RAM descending");
        window.click("sort-memory", cx);
        assert_below(window, &UNREADABLE, &READABLE, "RAM ascending");
        window.click("sort-threads", cx);
        assert_below(window, &UNREADABLE, &READABLE, "threads descending");
        window.click("sort-threads", cx);
        assert_below(window, &UNREADABLE, &READABLE, "threads ascending");
    })
    .expect("sort with unreadable rows");
}

#[gpui_kit::test]
fn app_with_an_unreadable_member_shows_dashes_and_sorts_last(cx: &mut TestAppContext) {
    let handle = fixture(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("apps", cx);
        assert_eq!(window.find("cpu-301").label(), Some("—"));
        assert_eq!(window.find("memory-301").label(), Some("—"));
        assert_eq!(window.find("cpu-101").label(), Some("50.0"));
        assert_below(
            window,
            &["row-301"],
            &["row-101", "row-201"],
            "CPU descending",
        );
        window.click("sort-cpu", cx);
        assert_below(
            window,
            &["row-301"],
            &["row-101", "row-201"],
            "CPU ascending",
        );
    })
    .expect("app grouping with an unreadable member");
}

#[gpui_kit::test]
fn row_click_opens_detail_and_second_click_closes_it(cx: &mut TestAppContext) {
    let handle = fixture(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("detail").is_none());
        window.click("row-101", cx);
        assert_eq!(window.find("detail-name").label(), Some("Atlas"));
        assert_eq!(window.find("detail-pid").label(), Some("101"));
        assert_eq!(window.find("detail-parent").label(), Some("—"));
        assert_eq!(window.find("detail-user").label(), Some("demo"));
        assert_eq!(window.find("detail-threads").label(), Some("12"));
        assert_eq!(window.find("detail-cpu").label(), Some("35.0%"));
        assert_eq!(window.find("detail-memory").label(), Some("500.0 MB"));
        assert!(window.find("detail-cpu-history").visible());
        window.click("row-101", cx);
        assert!(window.try_find("detail").is_none());
        window.click("row-1", cx);
        assert_eq!(window.find("detail-name").label(), Some("kernel_task"));
        assert_eq!(window.find("detail-app").label(), Some("—"));
        window.press("escape", cx);
        assert!(window.try_find("detail").is_none());
    })
    .expect("process detail");
}

#[gpui_kit::test]
fn app_click_lists_member_processes(cx: &mut TestAppContext) {
    let handle = fixture(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("apps", cx);
        window.click("row-101", cx);
        assert_eq!(window.find("detail-name").label(), Some("Atlas"));
        assert_eq!(window.find("detail-count").label(), Some("2 processes"));
        assert_eq!(window.find("detail-member-101").label(), Some("Atlas"));
        assert_eq!(
            window.find("detail-member-102").label(),
            Some("Atlas Helper")
        );
        assert!(window.try_find("row-102").is_none());
        window.click("detail-member-102", cx);
        assert_eq!(window.find("detail-name").label(), Some("Atlas Helper"));
        assert_eq!(window.find("detail-parent").label(), Some("101"));
        window.click("search", cx);
        window.input("atlas", cx);
    })
    .expect("filter while a member is open");
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("detail-name").label(), Some("Atlas Helper"));
        window.click("processes", cx);
        assert!(window.try_find("detail").is_none());
        assert!(window.find("row-102").visible());
    })
    .expect("app detail");
}

#[gpui_kit::test]
fn hidden_row_closes_detail(cx: &mut TestAppContext) {
    let handle = fixture(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("row-201", cx);
        assert_eq!(window.find("detail-name").label(), Some("Terminal"));
        window.click("search", cx);
        window.input("nomatch", cx);
    })
    .expect("filter");
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("empty").label(), Some("No matching processes"));
        assert!(window.try_find("detail").is_none());
    })
    .expect("detail closed with the row");
}

#[gpui_kit::test]
fn view_menu_focuses_memory_and_processes(cx: &mut TestAppContext) {
    let handle = fixture(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("view", cx);
        window.click("view-memory", cx);
        assert!(window.find("panel-memory").visible());
        assert!(window.try_find("panel-cpu").is_none());
        assert!(window.try_find("panel-disk").is_none());
        assert!(window.find("sort-memory").visible());
        assert!(window.try_find("sort-cpu").is_none());
        assert!(window.try_find("sort-threads").is_none());
        window.click("view", cx);
        window.click("view-processes", cx);
        assert!(window.find("sort-memory").visible());
        assert!(window.find("sort-pid").visible());
        assert!(window.try_find("resource-strip").is_none());
        window.click("view", cx);
        window.click("view-all", cx);
        assert!(window.find("panel-cpu").visible());
        assert!(window.find("panel-memory").visible());
        assert!(window.find("sort-cpu").visible());
        assert!(window.find("sort-threads").visible());
    })
    .expect("view menu");
}

#[gpui_kit::test]
fn pause_interval_and_charts_controls_change_visible_state(cx: &mut TestAppContext) {
    let handle = fixture(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.click("interval", cx);
        window.click("pause", cx);
        assert!(
            window
                .find("status")
                .label()
                .expect("status label")
                .contains("Paused")
        );
        window.click("interval", cx);
        window.click("rate-2", cx);
        assert_eq!(
            window.find("interval").label(),
            Some("Refresh every 2 seconds")
        );
        window.click("charts", cx);
        assert!(window.try_find("resource-strip").is_none());
        window.click("charts", cx);
        assert!(window.find("resource-strip").visible());
    })
    .expect("native toolbar flow");
}
