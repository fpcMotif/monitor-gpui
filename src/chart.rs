use gpui_kit::{prelude::*, *};

/// Draws a compact, right-aligned sparkline across sixty time slots.
///
/// GPUI's canvas element gives this view direct access to the paint API. Its
/// parent chooses the size; the canvas uses those bounds for every point.
/// `fill` is the opacity of the area under the line; zero draws the line alone.
pub fn sparkline(values: Vec<f32>, color: u32, fill: f32, max: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            const SLOT_COUNT: usize = 60;

            let values = if values.len() > SLOT_COUNT {
                &values[values.len() - SLOT_COUNT..]
            } else {
                &values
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

            let at = |index: usize| {
                let slot = first_slot + index;
                let x = bounds.origin.x + slot_width * (slot as f32 + 0.5);
                let value = values[index].clamp(0., scale_max);
                let y = bounds.origin.y + height * (1. - value / scale_max);
                point(x, y)
            };
            let first = at(0);
            let last = at(values.len() - 1);

            // Close the filled shape at the bottom of the chart so the area
            // remains translucent while the parent still paints the background.
            let mut area = PathBuilder::fill();
            area.move_to(point(first.x - slot_width * 0.5, baseline));
            area.line_to(first);
            for index in 1..values.len() {
                area.line_to(at(index));
            }
            area.line_to(point(last.x + slot_width * 0.5, baseline));
            area.close();
            if fill > 0.
                && let Ok(path) = area.build()
            {
                window.paint_path(path, rgb(color).opacity(fill));
            }

            // A one-sample history still gets a short visible stroke.
            let mut line = PathBuilder::stroke(px(1.));
            if values.len() == 1 {
                line.move_to(point(first.x - px(0.5), first.y));
            } else {
                line.move_to(first);
            }
            for index in 1..values.len() {
                line.line_to(at(index));
            }
            if values.len() == 1 {
                line.line_to(point(first.x + px(0.5), first.y));
            }
            if let Ok(path) = line.build() {
                window.paint_path(path, rgb(color));
            }
        },
    )
    .size_full()
}
