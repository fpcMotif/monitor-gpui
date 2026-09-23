use gpui_kit::{prelude::*, *};

/// Draws a compact, right-aligned sparkline across sixty time slots.
///
/// GPUI's canvas element gives this view direct access to the paint API. Its
/// parent chooses the size; the canvas uses those bounds for every point.
pub fn sparkline(values: Vec<f32>, color: u32, max: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            const SLOT_COUNT: usize = 60;

            let values = if values.len() > SLOT_COUNT {
                &values[values.len() - SLOT_COUNT..]
            } else {
                &values[..]
            };

            if values.is_empty() {
                return;
            }

            let width = bounds.size.width;
            let height = bounds.size.height;
            if width <= px(0.) || height <= px(0.) {
                return;
            }

            let scale_max = max.max(1.);
            let slot_width = width / SLOT_COUNT as f32;
            let first_slot = SLOT_COUNT - values.len();
            let baseline = bounds.origin.y + height;

            let points: Vec<_> = values
                .iter()
                .enumerate()
                .map(|(index, value)| {
                    let slot = first_slot + index;
                    let x = bounds.origin.x + slot_width * (slot as f32 + 0.5);
                    // Clamp only the value used to draw; caller data stays intact.
                    let value = value.clamp(0., scale_max);
                    let y = bounds.origin.y + height * (1. - value / scale_max);
                    point(x, y)
                })
                .collect();

            // Close the filled shape at the bottom of the chart so the area
            // remains translucent while the parent still paints the background.
            let mut area = PathBuilder::fill();
            let first = points[0];
            let Some(&last) = points.last() else {
                return;
            };
            area.move_to(point(first.x - slot_width * 0.5, baseline));
            area.line_to(first);
            for point in points.iter().copied().skip(1) {
                area.line_to(point);
            }
            area.line_to(point(last.x + slot_width * 0.5, baseline));
            area.close();
            if let Ok(path) = area.build() {
                window.paint_path(path, rgb(color).opacity(0.22));
            }

            // A one-sample history still gets a short visible stroke.
            let mut line = PathBuilder::stroke(px(1.));
            if points.len() == 1 {
                line.move_to(point(first.x - px(0.5), first.y));
            } else {
                line.move_to(first);
            }
            for point in points.iter().copied().skip(1) {
                line.line_to(point);
            }
            if points.len() == 1 {
                line.line_to(point(first.x + px(0.5), first.y));
            }
            if let Ok(path) = line.build() {
                window.paint_path(path, rgb(color));
            }
        },
    )
    .size_full()
}
