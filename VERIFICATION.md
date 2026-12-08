# Prototype verification

Verified locally on September 23, 2026, using macOS 27.0 on Apple Silicon.
This is the first learning milestone. Full Reaper parity remains outside its scope.

| Check | Observed result | Evidence |
| --- | --- | --- |
| `mise run test` | Four GPUI interaction tests and one live binary probe passed | `artifacts/tests-final.txt` |
| `mise run check` | Formatting and Clippy passed, including the recording example | `artifacts/checks-final.txt` |
| `mise run bundle-release` | Optimized native app built and opened | `artifacts/release-final.txt` |
| Native app interaction | Live charts, application grouping, search, pause, and quit observed | Computer Use inspection |
| `mise run record-flow` | Seven fixture states rendered through GPUI Metal and encoded as MP4 | `artifacts/flow.mp4`, `artifacts/flow/manifest.txt` |
| External resource measurement | Average CPU 4.47%, peak RSS 137.81 MiB | `artifacts/performance-release-30s.txt` |

The release app remained visible at one-second sampling with roughly 740 processes during the 30-second measurement.
CPU percentages use one core as 100%. The host has 12 logical cores and 24 GiB RAM.
There was no interaction or build during that measurement.
These results describe one local run, not a frame-time benchmark or a guarantee across machines.

A three-second stack sample showed the main thread mostly idle.
Process scanning accounted for most sampled background work.
The application offers slower intervals without adding collector complexity to the learning code.

The earlier debug measurement in `artifacts/performance-observed-30s.txt` exceeded the CPU budget during other activity.
It is retained as exploratory evidence and does not establish idle release performance.

The video uses synthetic fixture data and real headless Metal rendering.
It is a sequence of UI states, not a desktop screen recording or animation smoothness measurement.
The live native window was inspected separately through Computer Use.

The UI tests first failed on missing controls before implementation.
That output is retained in `artifacts/ui-red.txt`.
The tests cover search, empty results, grouping, CPU sort reversal, pause, interval selection, and chart visibility.

The measured executable and app bundle executable share this SHA-256.

```text
5239aae6c0e0e756d84d1d71feb7b2961b26923ac875219098248370746a3dfa
```

This directory has no Git revision. `artifacts/source-sha256.txt` records the final source and configuration hashes.
The recording manifest's unknown revision therefore does not identify a Git commit.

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
