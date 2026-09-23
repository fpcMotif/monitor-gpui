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
    process::Command,
    sync::Arc,
};

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("Flow recording requires macOS Metal headless rendering.");
    std::process::exit(1);
}

#[cfg(target_os = "macos")]
fn main() -> Result<(), Box<dyn Error>> {
    let output = PathBuf::from("artifacts/flow");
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
    let window_id = handle.into();

    save_frame(&mut cx, window_id, &output, 0, "processes")?;
    record_step(&mut cx, window_id, &output, 1, "apps", |window, cx| {
        window.click("apps", cx);
    })?;
    record_step(
        &mut cx,
        window_id,
        &output,
        2,
        "search-atlas",
        |window, cx| {
            window.click("search", cx);
            window.input("atlas", cx);
        },
    )?;
    record_step(
        &mut cx,
        window_id,
        &output,
        3,
        "search-empty",
        |window, cx| {
            window.click("search", cx);
            window.press("cmd-a", cx);
            window.input("nomatch", cx);
        },
    )?;
    record_step(
        &mut cx,
        window_id,
        &output,
        4,
        "search-cleared",
        |window, cx| {
            window.click("search", cx);
            window.press("cmd-a", cx);
            window.press("backspace", cx);
        },
    )?;
    record_step(&mut cx, window_id, &output, 5, "paused", |window, cx| {
        window.click("pause-toolbar", cx);
    })?;
    record_step(
        &mut cx,
        window_id,
        &output,
        6,
        "charts-hidden",
        |window, cx| {
            window.click("charts", cx);
        },
    )?;

    let revision = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|result| result.status.success())
        .map(|result| String::from_utf8_lossy(&result.stdout).trim().to_owned())
        .filter(|revision| !revision.is_empty())
        .unwrap_or_else(|| "unknown".to_owned());
    fs::write(
        output.join("manifest.txt"),
        format!(
            "source revision: {revision}\ncommand: mise exec -- cargo run --locked --features test-support --example record_flow\nvideo command: swift scripts/encode-flow.swift artifacts/flow artifacts/flow.mp4\nrenderer: GPUI headless Metal\ndata: synthetic fixture only\nwindow: 1000x680\nframes: 12 fps, one second per state\nflow: processes, apps, search atlas, no matches, cleared search, paused, charts hidden\n"
        ),
    )?;

    println!(
        "Recorded seven synthetic Metal frames in {}",
        output.display()
    );
    Ok(())
}

#[cfg(target_os = "macos")]
fn record_step(
    cx: &mut HeadlessAppContext,
    window: gpui_kit::AnyWindowHandle,
    output: &Path,
    index: usize,
    state: &str,
    action: impl FnOnce(&mut Window, &mut gpui_kit::App),
) -> Result<(), Box<dyn Error>> {
    cx.update_window(window, |_, window, cx| action(window, cx))?;
    // Let entity subscriptions run before taking the next rendered frame.
    cx.run_until_parked();
    save_frame(cx, window, output, index, state)
}

#[cfg(target_os = "macos")]
fn save_frame(
    cx: &mut HeadlessAppContext,
    window: gpui_kit::AnyWindowHandle,
    output: &Path,
    index: usize,
    _state: &str,
) -> Result<(), Box<dyn Error>> {
    let path = output.join(format!("frame-{index:03}.png"));
    cx.update_window(window, |_, window, cx| window.render_frame(cx))?;
    cx.capture_screenshot(window)?.save(path)?;
    Ok(())
}
