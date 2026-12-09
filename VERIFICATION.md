# Prototype verification

Verified locally on December 8, 2026, using macOS 27.3 (build 26C5047e) on Apple Silicon.
The source is Git commit `5dc305e3fd35ff4ae889ad843d175eb170ae4710`.
This is the first learning milestone. Full Reaper parity remains outside its scope.

| Check | Observed result | Evidence |
| --- | --- | --- |
| `cargo test --locked --features test-support` | 11 GPUI interaction tests, 3 live probe tests, and 26 of 26 design checks passed | `artifacts/tests-2026-12-08.txt` |
| `cargo fmt --check`, then Clippy with `-D warnings` | Passed, with only the upstream `block v0.1.6` warning | `artifacts/checks-2026-12-08.txt` |
| `cargo build --locked --release`, then `sh scripts/bundle.sh release` | Optimized native app built and opened | `artifacts/release-2026-12-08.txt` |
| Native app interaction | Live charts, application grouping, search, pause, and quit observed on September 23. Not repeated. | Computer Use inspection |
| `mise run record-flow` | Seven fixture states rendered through GPUI Metal and encoded as MP4 on September 23. Not repeated. | `artifacts/flow.mp4`, `artifacts/flow/manifest.txt` |
| External resource measurement, two runs | Average CPU 3.20% and 3.43%, peak RSS 121.61 MiB and 121.34 MiB | `artifacts/performance-release-2026-12-08.txt`, `artifacts/performance-release-2026-12-08-run2.txt` |

The checks ran through the toolchain's own `cargo` 1.98.1, not `mise run`.
The pinned `mr-boxington` 1.12.0 refuses the `blaze` key in the user's global mbx configuration.
The compiler, flags, and lockfile match the `mise` tasks.

## Baseline for ports

These are the five shared numbers from the porting plan, for the release bundle on the Processes view.

| Number | Value | Method | Evidence |
| --- | --- | --- | --- |
| Launch to first frame | Not measured | Needs the shared harness, `fpcMotif/ui-porting#5` | none |
| Idle footprint | 240 MB, peak 394 MB since launch | `/usr/bin/footprint -p PID` after 30 s idle, then after 60 s and 90 s | `artifacts/footprint-release-2026-12-08*.txt` |
| Idle CPU | 3.13% and 3.26% mean of 30 samples | `/usr/bin/top -l 30 -pid PID -stats pid,cpu,mem`, two runs | `artifacts/top-release-2026-12-08*.txt` |
| Sort click to frame | Not measured | Needs the harness and a `--bench-sort N` flag in the app | none |
| Bundle size | 18,244 KiB | `du -sk` on `target/Monitor GPUI.app` | `artifacts/bundle-size-2026-12-08.txt` |

The app was idle for 30 s after launch before the first run.
The two runs followed each other on the same process. About 907 processes were running.
CPU percentages use one core as 100%. The host has 12 logical cores and 24 GiB RAM.
The one-minute load average was between 11 and 14 during both runs, from other work on the host.
These results describe one local session, not a frame-time benchmark or a guarantee across machines.

Footprint and resident size differ by about two times for this app.
`scripts/measure.sh` and the app's Memory column read resident size (`src/metrics.rs:253`).
`GLOSSARY.md` defines Memory as physical footprint, which `footprint` reports.

The September 23 run measured average CPU 4.47% and peak RSS 137.81 MiB with about 740 processes.
That run measured an older source, so it is not comparable with the numbers above.
Its record stays in `artifacts/performance-release-30s.txt`.

On September 23, a three-second stack sample showed the main thread mostly idle.
Process scanning accounted for most sampled background work.
The application offers slower intervals without adding collector complexity to the learning code.

The earlier debug measurement in `artifacts/performance-observed-30s.txt` exceeded the CPU budget during other activity.
It is retained as exploratory evidence and does not establish idle release performance.

The video uses synthetic fixture data and real headless Metal rendering.
It is a sequence of UI states, not a desktop screen recording or animation smoothness measurement.
The live native window was inspected separately through Computer Use.

The UI tests first failed on missing controls before implementation.
That output is retained in `artifacts/ui-red.txt`.
The 11 interaction tests cover search, empty results, grouping, CPU sort reversal, unreadable values, the detail sheet, app members, the view menu, pause, interval selection, and chart visibility.

The measured executable and app bundle executable share this SHA-256.

```text
1c3cf2c7b8e7344c88578fc8e3e7659a459fc41f8fc0d5ae4e4577073df6d70a
```

`artifacts/source-sha256.txt` records the September 23 source and no longer matches it.
The recording manifest's unknown revision also refers to that September source.

To repeat the checks, run `mise run check` and `mise run test`.
For resource measurement, build and open the release bundle, then identify its PID with `pgrep -x monitor-gpui`.
Run `sh scripts/measure.sh PID artifacts/performance-new.txt 30` while leaving the dashboard idle.
Choose a fresh output filename. The measurement script refuses to overwrite earlier evidence.

## Design sync

On September 23, 2026, the interface was restyled to match a Reaper Monitor window.
Colours, band heights, control sizes, and type sizes were sampled from a 2x capture of that window.
`tests/design_system.rs` asserts 26 of those values on a headless Metal render of the fixture.
It first failed 22 of 24 checks on the earlier palette (`artifacts/design/red.txt`).
A later selected-row check failed before its fix (`artifacts/design/red-selected-row.txt`).
Final results are in `artifacts/design/tests.txt` and `artifacts/design/checks.txt`; `artifacts/flow.mp4` shows the restyled flow.
The earlier recording is kept as `artifacts/flow-before-design.mp4`.
The GPU panel, power columns, and efficiency-core chart are still absent.

GPU telemetry, power attribution, and Jev integration are deferred.
Disk counters remain estimates, as described in the README.
Full accessibility, IME, and window-size coverage have not been verified.
Rust reports an upstream future-compatibility warning for `block v0.1.6`; application Clippy checks pass.
