# Monitor GPUI

A small native macOS performance monitor for learning Rust and GPUI.
The compact dark interface takes inspiration from [Reaper Monitor](https://reaper.io/monitor).
Its colours, type, and sizes were measured from a Reaper Monitor window, pixel by pixel; `src/ui.rs` names each constant after its design token.
`tests/design_system.rs` renders the fixture through headless Metal and checks those surfaces, control states, and row sizes.
This first prototype focuses on the dashboard and essential monitoring, not complete feature parity.

Read [the working backwards product description and FAQ](PRODUCT.md) for the intended experience, scope, and success criteria.

## Run

Apple command-line developer tools and Mise are required.

```sh
cd /Users/martinfan/devv/monitor-gpui
mise trust
mise install
mise run run
```

Mise pins Rust 1.98.1, rustfmt, Clippy, LLVM tools, and Mr Boxington 1.12.0.
Project tasks route Cargo through the pinned build cache, including in non-interactive shells.
The project wrapper overrides an older, globally configured Cargo wrapper without changing global settings.

| Command | Purpose |
| --- | --- |
| `mise run run` | Native dashboard with live local data |
| `mise run fixture` | Deterministic synthetic data for UI learning |
| `mise run test` | GPUI interaction flows, 26 design checks, and one live metrics probe |
| `mise run check` | Formatting and Clippy |
| `mise run bundle-release` | Optimized `target/Monitor GPUI.app` |
| `mise run probe` | One live JSON sample, without opening a window |
| `mise run record-flow` | Render seven fixture states and encode a demonstration video |

No API key or cloud service is needed.
The video encoder refuses to overwrite `artifacts/flow.mp4`. Rename an existing recording before rerunning that task.

## First milestone

- Live CPU, memory, disk I/O, and network charts.
- Processes and grouped application bundles, with CPU and RAM histories.
- Search by name, PID, or user; sort by CPU, memory, name, threads, or PID.
- Click a row to open its detail sheet. Click it again, or press Escape, to close the sheet. An app row lists its processes.
- Pause/resume, chart visibility, and selectable sampling intervals.
- A View menu switches the dashboard among All, Memory, and Processes. Memory keeps the memory chart and RAM columns and sorts by RAM. Processes hides the charts and keeps name, CPU, RAM, PID, and user.
- Keyboard shortcuts: ⌘F search, Space pause, ⌘1 processes, ⌘2 apps, and ⌘Q quit.

GPU counters, energy attribution, process termination, tree views, and full settings are intentionally outside this milestone.

## Learn the code

1. Read `src/main.rs` for application startup, window options, themes, and the root entity.
2. Read `Monitor::new` in `src/ui.rs` for entities, focus, subscriptions, and background work.
3. Follow `accept` → `rebuild_rows` → `cx.notify()` → `Render::render` to see state become UI.
4. Read `row` and `uniform_list` to see why offscreen rows do not build chart elements.
5. Read `src/chart.rs` for a small reusable Canvas element and GPU path painting.
6. Read `src/metrics.rs` for the platform boundary, separate from rendering.
7. Run `tests/ui_flows.rs` to see real GPUI pointer and text-input dispatch in a headless window.

The sampling task holds a weak view reference and ends when its owning view closes.
The view stores its task and subscription because dropping those handles cancels their work.
`cx.notify()` requests a new render after state changes; there is no permanent animation loop.

Try a small exercise: change one chart color, run the fixture, and then run the interaction checks.
Next, add a new sort field using an existing header as your guide.

## Resource use

The default sampling interval is one second. Slow system collection runs on the background executor.
Process rows are virtualized, and history is bounded to 60 samples per active process or app.
Expired processes release their histories. PID plus process start time prevents history reuse across PID recycling.
Only visible rows create chart geometry. Sampling stops while paused.

Use an optimized build when measuring runtime costs:

```sh
mise run bundle-release
# Open target/Monitor GPUI.app, leave the dashboard idle, then find its PID.
pgrep -x monitor-gpui
sh scripts/measure.sh PID artifacts/performance-release.txt 30
```

The script measures cumulative CPU time and resident memory for the selected process.
It rejects unrelated PIDs, reused PIDs, incomplete measurements, and an existing output file.
Initial acceptance targets are average CPU below 5% of one core and peak RSS below 512 MiB.
These are ceilings, not performance claims. Consult `VERIFICATION.md` for observed results and conditions.

## Metric boundaries

CPU percentages per process can exceed 100% when several cores are busy.
System CPU is normalized across all cores. Memory displays decimal MB/GB.
Application grouping uses the first `.app` bundle in an executable path.
Some protected processes do not expose paths, users, or thread counts.

Disk values are estimates from sysinfo's volume counters. Shared APFS devices can be counted more than once.
Unavailable disk counters can also appear as zero. Network totals sum interfaces and can include local or tunnel traffic.
This prototype does not claim Activity Monitor or Reaper's exact accounting semantics.

Charts fill from real samples after launch. Fixture history is synthetic and explicitly labelled.
Changing the interval clears history so differently spaced samples do not share a misleading timeline.

## React Native macOS

`rn/` is a native macOS dashboard using Legend List and Legend State.
The GPUI app remains the baseline until matched release comparisons pass.
JavaScript dependencies are pinned and installed with Bun. CocoaPods installs the macOS native pods.

```sh
mise run rn-install
mise run rn-typecheck
mise run rn-test
mise run rn-mac
```

Fixture data is the default. Live collection calls the existing Rust binary through `CollectorModule`.
Set `MONITOR_COLLECTOR` when the binary is not at `target/debug/monitor-gpui`.

## References

- [GPUI Kit](https://gpui-kit.com/) supplies GPUI, components, and bundled icons.
- [GPUI Kit system monitor example](https://github.com/longbridge/gpui-kit/tree/main/examples/system_monitor) demonstrates collecting system metrics.
- [AprilNEA GPUI skills](https://github.com/AprilNEA/gpui-skills) and [cnwzhu GPUI skills](https://github.com/cnwzhu/gpui-skills) explain entities, rendering, and task lifetimes.
- [gpuix](https://github.com/remorses/gpuix) is a reference; this application uses Rust directly.
- [gpui-agent](https://github.com/stolinski/gpui-agent) is deferred. Its GPUI 0.3.5 patch differs from this project's 0.3.6 stack.
- [Mise Rust integration](https://mise.jdx.dev/lang/rust.html) describes toolchain and build-cache selection.

GPUI Kit and GPUI retain their Apache-2.0 licenses. Bundled Lucide icons retain their own license.
This project does not contain Reaper code or branding assets.
