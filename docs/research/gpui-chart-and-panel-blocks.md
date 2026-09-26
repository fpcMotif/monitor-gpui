# GPUI chart and panel building blocks (gpui-kit 0.6.6)

Research for issue #4. Versions read, exactly as pinned in `Cargo.lock` and
confirmed in each crate's own (registry-normalized) `Cargo.toml`:

- `gpui-kit` **0.6.6** — this app's direct dependency (`Cargo.toml:19`, `=0.6.6`).
- `gpui-kit` depends on the crate published as `gpui-pre` **0.3.6**, imported
  under the local name `gpui` (`gpui-kit-0.6.6/Cargo.toml:354-356`,
  `[dependencies.gpui] version = "=0.3.6" package = "gpui-pre"`). Everything
  the app calls as `gpui_kit::*` (canvas, `PathBuilder`, `Window`, div/
  mouse-event APIs) is `gpui-pre` 0.3.6's public API.
- `gpui-component` **0.6.6**, pulled in by gpui-kit's default `component`
  feature (`gpui-kit-0.6.6/Cargo.toml:41,47,361-363`); exposed to the app as
  `gpui_kit::component`.
- `gpui-base` **0.6.6**, a dependency of both gpui-kit and gpui-component;
  several APIs credited to gpui-component below (resizable panels, motion/
  spring) actually live here and are re-exported.
- All four crates were read from
  `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/`. No
  `~/.cargo/git/checkouts` directory exists on this machine — there is no
  local Zed or gpui git checkout to read.
- `README.md:105` records the project's one known GPUI version mismatch:
  `gpui-agent` (a separate project) pins GPUI **0.3.5**; this project's stack
  is **0.3.6** (`gpui-pre` above). That mismatch is unrelated to gpui-kit
  0.6.6 itself, which pins `gpui-pre` `=0.3.6` exactly.

Compile check: `examples/research_chart.rs` (throwaway, not committed) builds
a stacked area (hand-built with `PathBuilder`), a non-stacked `AreaChart`
with axis + built-in tooltip, and a fixed-width right panel via
`h_resizable`/`resizable_panel`, using this app's own `VecDeque<f32>`
histories zipped into one record type. `cargo build --example research_chart
--features test-support` **succeeds** (`Finished` dev profile) after one
fix: `AreaChart`'s `Y` type parameter requires `f64`, not `f32` (see below).

## One-screen answer

| Need | Available API | Version | File:Line | Caveat |
|---|---|---|---|---|
| Chart/plot/axis component (vs. raw canvas+`PathBuilder`) | Yes: `chart::{AreaChart, LineChart, BarChart, CandlestickChart, PieChart, RadarChart, SankeyChart}` + `plot::{PlotAxis, Grid, scale::*}` | gpui-component 0.6.6 | `src/chart/area_chart.rs:34-53`, `src/plot/axis.rs:53-64` | `AreaChart::y()` accepts several series but each is drawn from its own zero baseline — **not stacked**. `Y` must implement `scale::sealed::Sealed`, which is only implemented for `f64` (and `Decimal` under `decimal`) — **not `f32`** (confirmed by a build error). |
| Draw text inside a canvas (axis labels) | Yes: `Window::text_system().shape_line(..)` → `ShapedLine::paint(origin, font_size, align, None, window, cx)`, callable from a `canvas(..)` paint closure (it receives `&mut Window`) | gpui-pre 0.3.6 | `src/window.rs:2358` (`text_system()`); `src/text_system.rs:638` (`shape_line`); `src/text_system/line.rs:108` (`ShapedLine::paint`) | gpui-component's own axis/label code uses exactly this path — see `plot/label.rs:14-31,158-178` — so it is a proven pattern, not a guess. No need for absolutely-positioned divs for axis text. |
| Pointer position over a canvas | Yes, two ways: (a) `Window::on_mouse_event::<MouseMoveEvent>` registered from inside the canvas/element's own `paint`, reading `e.position`; (b) wrap the canvas in `div().on_mouse_move(..)` | gpui-pre 0.3.6 | `src/window.rs:5254` (`on_mouse_event`); `src/elements/div.rs:303` (`on_mouse_move`); `src/interactive.rs:494-496` (`MouseMoveEvent.position`); `src/window.rs:3204` (`mouse_position()`) | `Canvas<T>` (`elements/canvas.rs:23-27`) does **not** implement `InteractiveElement` — it has no `.on_mouse_move()` of its own. gpui-component's own chart tooltip does not use `InteractiveElement::on_mouse_move` either; it registers `window.on_mouse_event` and a `Hitbox` by hand inside a custom `Element::paint` (see the plot row below). |
| Stacked areas: filling the space between two paths with `PathBuilder` | Partial: `plot::shape::Stack::series()` computes per-point `(y0, y1)` bands; but `plot::shape::Area` (the shape gpui-component's own `AreaChart` uses) takes `y0` as **one constant `f32`**, not a per-point function | gpui-component 0.6.6 | `src/plot/shape/stack.rs:16-23,76-133` (`Stack`, `StackSeries`, `StackPoint{y0,y1}`); `src/plot/shape/area.rs:8-16,56-59` (`Area.y0: Option<f32>`, setter takes `f32` not `Fn`) | There is no "band between two curves" shape in `plot::shape` (only `Arc, Area, Bar, Line, Pie, RadialLine, Sankey, Stack` — `src/plot/shape.rs:1-20`). To render a real stacked area you must hand-build the closed polygon with `PathBuilder` from `Stack::series()`'s `y0`/`y1` (walk `y1` forward across points, then `y0` backward, `close()`) — the same shape this app's `src/chart.rs` sparkline already builds by hand. Confirmed compiling in `examples/research_chart.rs`'s `stacked_band()`. |
| Resizable split / side panel, or how to build one with a drag handle | Yes: `h_resizable`/`v_resizable` + `resizable_panel()` (a drag handle is added automatically between panels); also `Sidebar` (a purpose-built app sidebar). `Sheet` exists but is a slide-in **overlay**, not a persistent split. | gpui-base 0.6.6 (resizable), gpui-component 0.6.6 (Sidebar/Sheet) | `src/resizable/mod.rs:17-29` (`h_resizable`, `v_resizable`, `resizable_panel`); `src/resizable/panel.rs:224-229,275-286,363-379` (fixed-width pattern + auto handle); `src/sidebar/mod.rs:27-46` (`DEFAULT_WIDTH = 255px`, `SidebarCollapsible`); `src/sheet.rs:40-41` ("slides in from the side of the window") | `resizable_panel().size(px(220.)).flex_none()` keeps a fixed width while a sibling panel grows/shrinks — documented directly in `panel.rs`'s doc comment with that exact example. Every panel after the first gets an automatic drag handle (`resize_handle`, `panel.rs:363-379`); there is no way to add a resizable group member without also getting its handle. `Sidebar`'s width is a normal `Styled` `.w(px(N))`; default 255px, collapses to 48px icon rail or off-canvas, animated over 200ms (not drag-resizable by the user). |
| GPUI examples or Zed drawing similar charts | No dedicated chart example available locally | gpui-pre 0.3.6 | `examples/painting.rs:66-99` (closest local precedent: freehand `PathBuilder::fill()` shapes, not a chart) | No `~/.cargo/git/checkouts` exists on this machine, so there is no local Zed or `gpui`/`gpui-pre` git checkout to read charts from. `README.md:102` cites `https://github.com/longbridge/gpui-kit/tree/main/examples/system_monitor` as a chart precedent, but that example is not part of the published `gpui-kit`/`gpui-component` crates and is not present in the local registry checkout — not cited further per the "local sources only" instruction. |
| Redraw only on notify, or a continuous animation loop? | Only while something is actually moving. `gpui_base::motion::spring`/`transition` call `window.request_animation_frame()` **only** while a value hasn't settled, and return immediately (no frame request) once `target == position` and `velocity == 0`. Chart tooltip hover repaints are driven by real `MouseMoveEvent`s (`window.refresh()`), not a per-frame poll. | gpui-base 0.6.6 | `src/motion.rs:596-611` (settled fast-path, no frame request), `src/motion.rs:622-646` (steps + `window.request_animation_frame()` only while unsettled); gpui-component-macros `derive_into_plot.rs:207-236` (`window.refresh()` on `MouseMoveEvent`, `request_animation_frame()` only on a hover-visibility change under scrolling) | Safe against "must not animate continuously": a chart with no active hover/spring costs nothing extra per frame. Using `AreaChart`'s built-in hover (which drives its crosshair/dot via `spring`, `area_chart.rs:296-319`) will request frames while the pointer is moving toward a new tooltip target, and stop once it settles — it does not free-run. |

## Evidence detail

### 1. Chart/plot components exist beyond canvas + `PathBuilder`

`gpui-component-0.6.6/src/lib.rs:34,62` declares `pub mod chart;` and `pub mod
plot;`. `src/chart/mod.rs:9-15` re-exports `AreaChart, BarChart,
CandlestickChart, LineChart, PieChart, RadarChart, SankeyChart`. `plot/mod.rs`
defines the `Plot` trait (`paint`, `id`, `tooltip_state`, `hover`, `tooltip`)
that each chart implements via `#[derive(IntoPlot)]`
(`area_chart.rs:34,177-370`). This is materially more than this app's
`src/chart.rs`, which only has a hand-rolled `sparkline()` — one `canvas` with
`PathBuilder::fill()`/`PathBuilder::stroke()`, 60 fixed slots, no axis, no
hover (`src/chart.rs:7-84`).

`AreaChart::new<I>(data: I)` takes `Vec<T>` plus one `x` accessor
(`Fn(&T) -> X`) and one-or-more `y` accessors (`Fn(&T) -> Y`,
`area_chart.rs:60-105`). `X: Into<SharedString>` (labels are just strings —
there is no dedicated time-scale type; a caller formats a time string itself,
e.g. via `build_point_x_labels`, `chart/mod.rs:58-87`). `Y` is bounded by
`Clone + Copy + PartialOrd + Num + ToPrimitive + Sealed`
(`area_chart.rs:39`), and `scale::sealed::Sealed` is implemented **only** for
`f64` (`plot/scale/sealed.rs:1-6`):

```rust
pub trait Sealed {}
impl Sealed for f64 {}
#[cfg(feature = "decimal")]
impl Sealed for rust_decimal::Decimal {}
```

Building `examples/research_chart.rs` against this app's `f32` histories
first failed with `the trait bound f32: scale::sealed::Sealed is not
satisfied` on `AreaChart::new/.x/.y`; casting each accessor's return to `f64`
(`d.cpu as f64`) fixed it. **This app's `VecDeque<f32>` histories cannot be
handed to `AreaChart`/`LineChart`/`BarChart` directly — values need a per-
point `as f64` cast first.**

### 2. Drawing text inside a canvas

`gpui-component`'s own axis/tick labels are painted with the same low-level
API a hand-rolled canvas would use — there is no special "canvas text"
primitive beyond this:

```rust
// src/plot/label.rs:14-31
fn shape_label(text: &SharedString, font_size: Pixels, color: Hsla, window: &mut Window) -> ShapedLine {
    let text_run = TextRun { len: text.len(), font: window.text_style().font(), color, .. };
    window.text_system().shape_line(text.clone(), font_size, &[text_run], None)
}
// src/plot/label.rs:170-176 (PlotLabel::paint)
let line = shape_label(text, *font_size, *color, window);
let _ = line.paint(origin, *font_size, *align, None, window, cx);
```

`Window::text_system()` (`gpui-pre-0.3.6/src/window.rs:2358`) returns
`&Arc<WindowTextSystem>`; `WindowTextSystem::shape_line`
(`gpui-pre-0.3.6/src/text_system.rs:638`) shapes a `SharedString` into a
`ShapedLine`; `ShapedLine::paint`
(`gpui-pre-0.3.6/src/text_system/line.rs:108-126`) paints it at an origin.
Both are callable from inside a `canvas(prepaint, paint)` closure, since that
closure receives `&mut Window` (`gpui-pre-0.3.6/src/elements/canvas.rs:10-19`).
Absolutely-positioned divs are one option (and is what `PlotAxis`/`Grid` use
for the axis *line*, via `PathBuilder`, `axis.rs:170-177`), but per-glyph
label text does not need them — `shape_line`/`ShapedLine::paint` is the
proven, in-canvas path.

### 3. Pointer position over a canvas

`Canvas<T>` (`gpui-pre-0.3.6/src/elements/canvas.rs:23-27`) implements only
`Element` and `Styled` — no `InteractiveElement`, so it has no
`.on_mouse_move()`/`.on_hover()` builder methods of its own. Two ways to get
pointer position over it:

- Wrap it: `div().on_mouse_move(|e: &MouseMoveEvent, window, cx| ..)`
  (`gpui-pre-0.3.6/src/elements/div.rs:303-313`, imperative form; fluent form
  at `div.rs:1000-1004`). `MouseMoveEvent.position: Point<Pixels>`
  (`gpui-pre-0.3.6/src/interactive.rs:494-496`).
- Register the listener from inside a custom element's own `paint`, as
  gpui-component's `IntoPlot` derive does — it calls
  `window.on_mouse_event::<MouseMoveEvent>(..)` directly
  (`gpui-pre-0.3.6/src/window.rs:5254`; used at
  `gpui-component-macros-0.6.6/src/derive_into_plot.rs:220-236`), reads
  `window.mouse_position()` (`gpui-pre-0.3.6/src/window.rs:3204`) against a
  `Hitbox` it inserted itself (`Hitbox::is_hovered`, occlusion-aware — an open
  popup above the plot correctly hides its tooltip), and calls
  `window.refresh()` to schedule a repaint. `on_hover` (`div.rs:672-686`)
  gives only a `bool`, not a position, so it is not useful for "value under
  the pointer" by itself.

### 4. Stacked areas

`plot::shape::Stack` (`src/plot/shape/stack.rs`) computes the d3-style stack:
`Stack::new().data(..).keys(..).value(|d, key| ..).series()` returns one
`StackSeries<T>` per key, each holding `Vec<StackPoint<T>>` with `y0`
(baseline) and `y1` (topline) per data point (`stack.rs:4-23,76-133`, unit-
tested at `stack.rs:149-190`). This is real, tested stacking math.

But `plot::shape::Area` — the shape `AreaChart` itself paints with — takes
`y0` as a single constant:

```rust
// src/plot/shape/area.rs:8-16
pub struct Area<T> {
    data: Vec<T>,
    x: Box<dyn Fn(&T) -> Option<f32>>,
    y0: Option<f32>,                       // constant, not Fn(&T) -> f32
    y1: Box<dyn Fn(&T) -> Option<f32>>,
    ..
}
// area.rs:56-59
pub fn y0(mut self, y0: f32) -> Self { self.y0 = Some(y0); self }
```

There is no shape in `plot::shape` for "the band between two curves"
(`plot/shape.rs:1-20` lists only `Arc, Area, Bar, Line, Pie, RadialLine,
Sankey, Stack` — no `Band`). So `Stack`'s per-point `y0`/`y1` cannot be handed
straight to `Area`; painting an actual stacked band means walking
`StackSeries::points` and building the closed polygon by hand with
`PathBuilder` — `move_to` the first `y1`, `line_to` across all `y1`s, then
`line_to` back across all `y0`s in reverse, `close()` — exactly the technique
this app's `src/chart.rs:49-63` sparkline already uses for its single-series
fill. `examples/research_chart.rs`'s `stacked_band()` does this for two
series (`cpu`, `memory`) and compiles.

### 5. Resizable split / side panel

`gpui_base::resizable` (re-exported by `gpui-component`'s
`pub mod resizable` shim, `gpui-component-0.6.6/src/lib.rs:67-73`, and by
`gpui-kit::component::resizable`):

```rust
// gpui-base-0.6.6/src/resizable/mod.rs:17-29
pub fn h_resizable(id: impl Into<ElementId>) -> ResizablePanelGroup { .. .axis(Axis::Horizontal) }
pub fn v_resizable(id: impl Into<ElementId>) -> ResizablePanelGroup { .. }
pub fn resizable_panel() -> ResizablePanel { ResizablePanel::new() }
```

Usage sketch, straight from `ResizablePanel`'s own doc comment
(`resizable/panel.rs:224-229`):

```rust
h_resizable("layout")
    .child(resizable_panel().size(px(220.)).flex_none().child(sidebar))
    .child(resizable_panel().child(content))               // flexible
    .child(resizable_panel().size(px(280.)).flex_none().child(metadata))
```

`ResizablePanel::size(px(N))` sets the initial/fixed size; `.flex_none()`
(a plain `Styled` override) stops it from also growing when a sibling shrinks
— together they keep a right panel at a fixed width
(`resizable/panel.rs:275-286` for the builder methods, `:340-353` for how
`initial_size`/`panel_state.size` become `flex_basis`). A drag handle
(`resize_handle`, `resizable/resize_handle.rs`) is inserted automatically
before every panel except the first (`panel.rs:363-379`) — there is no
handle-less variant; a caller wanting a *fixed, non-draggable* right panel
would need to render it outside the `ResizablePanelGroup` (e.g. a plain
`div().w(px(240.))` beside a plain flexible content `div()`) rather than as a
`resizable_panel()`.

`Sidebar` (`gpui-component-0.6.6/src/sidebar/mod.rs:27-46`) is a separate,
purpose-built component: `DEFAULT_WIDTH = px(255.)`, `COLLAPSED_WIDTH =
px(48.)`, with `SidebarCollapsible::{Icon, Offcanvas, None}` modes and a
200ms eased width transition (`SIDEBAR_TRANSITION_DURATION`). Its width comes
from the ordinary `Styled::w()` call (`sidebar_expanded_width(&self.style)`
reads it back, `mod.rs:400`), so `Sidebar::new(..).side(Side::Right).w(px(280.))`
keeps a fixed 280px width. It is not user-drag-resizable; only
collapse/expand is built in.

`Sheet` (`gpui-component-0.6.6/src/sheet.rs:40-41`, doc comment: "Sheet
component that slides in from the side of the window") is a modal overlay,
not a persistent side-by-side split — not a fit for an always-visible right
panel.

### 6. GPUI examples or Zed drawing similar charts

No git checkout of Zed or of the `gpui`/`gpui-pre` upstream repository exists
on this machine (`~/.cargo/git/checkouts` does not exist; every
`gpui*`/`gpui-pre*`/`gpui-component*` source here comes from
`~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/`, i.e. published
crates.io tarballs). Published crates commonly exclude non-essential example
assets; `gpui-pre-0.3.6` still ships an `examples/` directory
(`gpui-pre-0.3.6/examples/`), but nothing in it draws a chart — the closest
relative is `examples/painting.rs:66-99`, a freehand shapes/drawing demo
using `PathBuilder::fill()` for arbitrary polygons, not axes or data series.
`gpui-component-0.6.6` ships no `examples/` directory at all in the published
package. `README.md:102` names
`https://github.com/longbridge/gpui-kit/tree/main/examples/system_monitor` as
a chart precedent, but per the research instructions this was not fetched
from the web since it is not a local source; it is recorded here only as a
pointer the README already gives.

### 7. Redraw-on-notify vs. animation loop

`gpui_base::motion::spring` (`gpui-base-0.6.6/src/motion.rs:573-647`) is the
mechanism `AreaChart`'s hover crosshair/dots ride
(`chart/area_chart.rs:296-319`, `chart/mod.rs:39-41`
`pointer_spring`). Its fast path, taken whenever nothing is moving:

```rust
// motion.rs:596-611
let at_rest_on_target = snapshot.state.position == target_position && snapshot.state.velocity == 0.0;
if at_rest_on_target {
    return target.resolve(target_position);   // no state write, no frame request
}
```

Only when actually stepping toward a new target does it call
`window.request_animation_frame()` (`motion.rs:645`), and it stops the moment
`config.is_settled(..)` (`motion.rs:635-638`). `gpui_base::motion::transition`
(used for hover fade-in/out, `plot/tooltip.rs:372-378`) follows the same
settle-then-stop shape.

Separately, the actual repaint trigger for a hovered chart is a real mouse
event, not a timer: `derive_into_plot.rs:220-236` registers
`window.on_mouse_event::<MouseMoveEvent>` and calls `window.refresh()` only
when the tracked cursor cell's value changed; the one
`request_animation_frame()` call outside of `spring`/`transition`
(`derive_into_plot.rs:216`) fires only to correct tooltip visibility when
scrolling moves the plot under a stationary cursor (no `MouseMoveEvent` is
emitted by a scroll) — not a per-frame poll. **Net: an idle chart (no hover,
no in-flight spring) requests zero extra frames; the app's "must not animate
continuously" requirement is compatible with using these APIs as long as the
hover/spring features are the only source of frame requests.**

## What was not verified

- Whether `LineChart`/`BarChart` share `AreaChart`'s exact `f64`-only `Y`
  bound was not individually re-verified per chart type (they share the same
  `scale::sealed::Sealed` bound structurally, per `plot/scale/sealed.rs`, but
  each chart's own generic bounds were not re-read line by line).
- `examples/research_chart.rs` was built (`cargo build --example
  research_chart --features test-support`, succeeded) but not run — it opens
  a headless Metal window on macOS and was not executed, so runtime/visual
  behavior (actual pixel layout, hover interaction) is unverified, only
  compilation against this app's GPUI/data types.
- The `longbridge/gpui-kit` `system_monitor` example named in `README.md:102`
  was not read (no local copy; out of scope per "do not browse the web for
  Zed" and the broader "local sources only" instruction extended here to all
  non-local examples).
