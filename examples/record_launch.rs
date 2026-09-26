#[cfg(target_os = "macos")]
use gpui_kit::{
    AppContext, HeadlessAppContext, Window,
    component::{Root, Theme, ThemeMode},
    px, size,
    test::TestWindowExt,
};
#[cfg(target_os = "macos")]
use monitor_gpui::{assets::AppAssets, ui::Monitor};
#[cfg(target_os = "macos")]
use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("Launch frame capture requires macOS Metal headless rendering.");
    std::process::exit(1);
}

// Captures the fixture states shown in the launch videos (launch-video/remotion and launch-video/hyperframes).
#[cfg(target_os = "macos")]
fn main() -> Result<(), Box<dyn Error>> {
    let output = PathBuf::from("artifacts/launch-frames");
    fs::create_dir_all(&output)?;

    let mut cx = HeadlessAppContext::with_platform(
        gpui_kit::platform::current_platform(true).text_system(),
        Arc::new(AppAssets),
        gpui_kit::platform::current_headless_renderer,
    );
    cx.update(gpui_kit::init);

    let handle = cx.open_window(size(px(1000.), px(680.)), |window, cx| {
        Theme::change(ThemeMode::Dark, Some(window), cx);
        let view = cx.new(|cx| Monitor::new(true, window, cx));
        cx.new(|cx| Root::new(view, window, cx))
    })?;
    let window = handle.into();

    capture(&mut cx, window, &output, "processes", |_, _| {})?;
    capture(&mut cx, window, &output, "apps", |window, cx| {
        window.click("apps", cx);
    })?;
    capture(&mut cx, window, &output, "app-detail", |window, cx| {
        window.click("row-101", cx);
    })?;
    capture(&mut cx, window, &output, "search-atlas", |window, cx| {
        window.click("processes", cx);
        window.click("search", cx);
        window.input("atlas", cx);
    })?;
    capture(&mut cx, window, &output, "process-detail", |window, cx| {
        window.click("row-101", cx);
    })?;
    capture(&mut cx, window, &output, "paused", |window, cx| {
        window.press("escape", cx);
        window.click("search", cx);
        window.press("cmd-a", cx);
        window.press("backspace", cx);
        window.click("pause-toolbar", cx);
    })?;

    println!("Recorded launch frames in {}", output.display());
    Ok(())
}

#[cfg(target_os = "macos")]
fn capture(
    cx: &mut HeadlessAppContext,
    window: gpui_kit::AnyWindowHandle,
    output: &Path,
    state: &str,
    action: impl FnOnce(&mut Window, &mut gpui_kit::App),
) -> Result<(), Box<dyn Error>> {
    cx.update_window(window, |_, window, cx| action(window, cx))?;
    // Let entity subscriptions run before rendering the next state.
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.render_frame(cx))?;
    cx.capture_screenshot(window)?
        .save(output.join(format!("{state}.png")))?;
    Ok(())
}
