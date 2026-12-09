//! Renders the fixture dashboard through GPUI's headless Metal renderer and checks
//! it against the design system measured from Reaper Monitor at 2x on macOS 27.
//!
//! The Mac platform must be created on the main thread, so this test has no harness.

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("Design checks require macOS Metal headless rendering.");
}

#[cfg(target_os = "macos")]
fn main() {
    mac::run();
}

#[cfg(target_os = "macos")]
mod mac {
    use gpui_kit::{
        AppContext, HeadlessAppContext,
        component::{Root, Theme, ThemeMode},
        px, size,
        test::TestWindowExt,
    };
    use monitor_gpui::{assets::AppAssets, ui::Monitor};
    use std::sync::Arc;

    // Values sampled from the reference window; see the design system's tokens.json.
    const SURFACE_BASE: u32 = 0x1c1c20;
    const SURFACE_PANEL: u32 = 0x232328;
    const SURFACE_RAISED: u32 = 0x27272c;
    const LINE: u32 = 0x323236;
    const LINE_SUBTLE: u32 = 0x2c2c30;
    const ACCENT: u32 = 0x7478c6;
    const ACCENT_SOFT: u32 = 0x3e3e67;
    const TEXT: u32 = 0xd5d6e0;
    const TEXT_MUTED: u32 = 0x7e7f8a;

    struct Frame {
        rgba: Vec<u8>,
        width: u32,
    }

    impl Frame {
        /// Colour at a point given in window points; the frame is rendered at 2x.
        fn at(&self, x: f32, y: f32) -> u32 {
            let offset = (((y * 2.) as u32 * self.width + (x * 2.) as u32) * 4) as usize;
            u32::from_be_bytes([
                0,
                self.rgba[offset],
                self.rgba[offset + 1],
                self.rgba[offset + 2],
            ])
        }
    }

    #[derive(Default)]
    struct Report {
        failures: Vec<String>,
        checks: usize,
    }

    impl Report {
        fn check(&mut self, passed: bool, message: String) {
            self.checks += 1;
            println!("{} {message}", if passed { "PASS" } else { "FAIL" });
            if !passed {
                self.failures.push(message);
            }
        }

        fn colour(&mut self, frame: &Frame, what: &str, x: f32, y: f32, expected: u32) {
            // Solid fills and pixel-aligned rules render exactly, so any difference is a real change.
            let actual = frame.at(x, y);
            self.check(
                actual == expected,
                format!("{what} at ({x}, {y}): expected #{expected:06x}, rendered #{actual:06x}"),
            );
        }

        /// The brightest pixel in a text cell is a fully covered glyph pixel: the ink colour itself.
        fn ink(&mut self, frame: &Frame, what: &str, cell: (f32, f32, f32, f32), expected: u32) {
            let (left, top, width, height) = cell;
            let brightest = (0..(height * 2.) as u32)
                .flat_map(|dy| (0..(width * 2.) as u32).map(move |dx| (dx, dy)))
                .map(|(dx, dy)| frame.at(left + dx as f32 / 2., top + dy as f32 / 2.))
                .max_by_key(|c| c.to_be_bytes().iter().map(|&b| b as u32).sum::<u32>())
                .unwrap_or(0);
            self.check(
                brightest == expected,
                format!("{what} ink: expected #{expected:06x}, rendered #{brightest:06x}"),
            );
        }

        fn length(&mut self, what: &str, actual: f32, expected: f32) {
            self.check(
                (actual - expected).abs() < 0.5,
                format!("{what}: expected {expected}, rendered {actual}"),
            );
        }
    }

    pub fn run() {
        let mut cx = HeadlessAppContext::with_platform(
            gpui_kit::platform::current_platform(true).text_system(),
            Arc::new(AppAssets),
            gpui_kit::platform::current_headless_renderer,
        );
        cx.update(gpui_kit::init);
        let handle = cx
            .open_window(size(px(1000.), px(680.)), |window, cx| {
                Theme::change(ThemeMode::Dark, Some(window), cx);
                let view = cx.new(|cx| Monitor::new(true, window, cx));
                cx.new(|cx| Root::new(view, window, cx))
            })
            .expect("open fixture window")
            .into();
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))
            .expect("render fixture frame");
        let image = cx.capture_screenshot(handle).expect("capture frame");
        let frame = Frame {
            width: image.width(),
            rgba: image.into_raw(),
        };

        let mut boxes = Vec::new();
        cx.update_window(handle, |_, window, _| {
            for id in [
                "processes",
                "apps",
                "pause-toolbar",
                "charts",
                "interval",
                "row-101",
                "row-102",
            ] {
                let bounds = window.find(id).bounds();
                boxes.push((
                    id,
                    f32::from(bounds.left()),
                    f32::from(bounds.top()),
                    f32::from(bounds.size.height),
                ));
            }
        })
        .expect("measure elements");

        let mut report = Report::default();

        // Reference bands: toolbar 37 + rule, resources 81 + rule, header 25 + rule, footer rule + 29.
        report.colour(&frame, "toolbar surface", 550., 3., SURFACE_PANEL);
        report.colour(&frame, "toolbar rule", 550., 37.25, LINE);
        report.colour(&frame, "resource strip surface", 550., 40., SURFACE_PANEL);
        report.colour(&frame, "resource strip rule", 550., 119.25, LINE);
        report.colour(&frame, "table header surface", 550., 122., SURFACE_PANEL);
        report.colour(&frame, "table header rule", 550., 145.25, LINE_SUBTLE);
        report.colour(&frame, "table surface", 550., 600., SURFACE_BASE);
        report.colour(&frame, "footer rule", 550., 650.25, LINE);
        report.colour(&frame, "footer surface", 550., 653., SURFACE_PANEL);

        for &(id, left, top, height) in &boxes[..5] {
            let middle = top + height / 2.;
            let (expected_height, fill, edge) = match id {
                // A segmented control: 22-point segments inset in a 26-point well.
                "processes" => (22., SURFACE_RAISED, None),
                "apps" => (22., SURFACE_BASE, None),
                // Only a switched-on toggle uses the accent.
                "charts" => (26., ACCENT_SOFT, Some(ACCENT)),
                "pause-toolbar" => (26., SURFACE_PANEL, Some(LINE_SUBTLE)),
                "interval" => (26., SURFACE_BASE, Some(LINE_SUBTLE)),
                _ => unreachable!(),
            };
            report.length(&format!("{id} height"), height, expected_height);
            report.colour(&frame, &format!("{id} fill"), left + 3., middle, fill);
            if let Some(edge) = edge {
                report.colour(&frame, &format!("{id} border"), left + 0.25, middle, edge);
            }
        }

        let (_, _, first_top, first_height) = boxes[5];
        let (_, _, second_top, _) = boxes[6];
        report.length("row height", first_height, 28.);
        report.length("row pitch", second_top - first_top, 28.);

        // Figures on the selected row's accent-soft fill must be text, not text-muted.
        cx.update_window(handle, |_, window, cx| window.click("row-101", cx))
            .expect("select a row");
        cx.run_until_parked();
        let mut cells = Vec::new();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            for id in ["cpu-101", "cpu-102"] {
                let bounds = window.find(id).bounds();
                cells.push((
                    f32::from(bounds.left()),
                    f32::from(bounds.top()),
                    f32::from(bounds.size.width),
                    f32::from(bounds.size.height),
                ));
            }
        })
        .expect("render selected row");
        let image = cx
            .capture_screenshot(handle)
            .expect("capture selected frame");
        let selected = Frame {
            width: image.width(),
            rgba: image.into_raw(),
        };
        report.ink(&selected, "selected row figure", cells[0], TEXT);
        report.ink(&selected, "unselected row figure", cells[1], TEXT_MUTED);

        println!(
            "{} of {} design checks passed",
            report.checks - report.failures.len(),
            report.checks
        );
        if !report.failures.is_empty() {
            std::process::exit(1);
        }
    }
}
