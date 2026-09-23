use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, WindowHandle, px, size};
use monitor_gpui::ui::Monitor;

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
