//! PROTOTYPE, throwaway. Captures each app split variant for
//! "How should the app split look?" (fpcMotif/monitor-gpui#5).
//! Run: mise exec -- cargo run --locked --features test-support --example record_app_split_prototype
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
    eprintln!("Frame capture requires macOS Metal headless rendering.");
    std::process::exit(1);
}

#[cfg(target_os = "macos")]
fn main() -> Result<(), Box<dyn Error>> {
    let output = PathBuf::from("artifacts/prototype-app-split");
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

    capture(&mut cx, window, &output, "a-browser", |window, cx| {
        window.click("apps", cx);
        window.click("row-300", cx);
    })?;
    capture(&mut cx, window, &output, "b-browser-cpu", |window, cx| {
        window.press("right", cx);
    })?;
    capture(&mut cx, window, &output, "b-browser-memory", |window, cx| {
        window.click("split-resource-memory", cx);
    })?;
    capture(&mut cx, window, &output, "c-browser", |window, cx| {
        window.press("right", cx);
    })?;
    capture(&mut cx, window, &output, "a-atlas", |window, cx| {
        window.press("right", cx);
        window.click("row-101", cx);
    })?;

    println!("Recorded app split prototype frames in {}", output.display());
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
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.render_frame(cx))?;
    cx.capture_screenshot(window)?
        .save(output.join(format!("{state}.png")))?;
    Ok(())
}
