# External performance check

Measure an already running, idle `monitor-gpui` process from a separate shell. The script never launches, controls, or stops the app. Use a release build for a meaningful baseline. `mise run release` builds that binary; start it separately, then pass its PID to the script.

Run from the repository root with a new output path for each run:

```sh
mise exec -- sh scripts/measure.sh PID artifacts/performance-idle.txt 30
```

The second argument is the output artifact. The optional third argument defaults to 30 seconds and accepts 1–300 seconds. The artifact records the exact invocation, UTC date, binary SHA-256, macOS version and build, architecture, core and memory counts, available Mise version, samples, and checked result. It contains no other process names or hostname. Keep the artifact with the tested revision; bundled `ps` and `awk` versions are identified by the recorded macOS build.

The script takes a baseline, then samples once per second. Average CPU is the change in cumulative process CPU seconds divided by elapsed wall seconds. Peak CPU is the largest one-second interval. RSS comes from `ps` in KiB; the script reports its average and peak in MiB. The first targets are average CPU at most 5% and peak RSS at most 512 MiB. A passing budget is an idle baseline, not a claim that every workload meets it.

Failure modes checked by the script:

1. A missing, invalid, foreign-owned, or non-`monitor-gpui` PID fails before creating an artifact.
2. An unreadable executable or unavailable counters fail instead of producing an apparent pass.
3. Exit, PID reuse, or an executable change during sampling fails the run.
4. Missing samples, invalid CPU time, or a non-increasing wall clock fail the run.
5. Average CPU above 5% or peak RSS above 512 MiB produces a failing artifact and exit code.
6. An existing output path is refused, preserving the earlier artifact.

`ps` CPU time has centisecond precision, while wall time uses whole seconds. Short runs have coarse peaks; use the 30-second default. Process CPU may exceed 100% when multiple cores are busy. RSS includes shared resident pages and can vary with macOS memory accounting. Other host activity also affects results. Dashboard disk rates sum sysinfo volume counters; shared APFS devices may be counted twice, and unavailable counters can appear as zero. The script does not inspect frame timing or responsiveness; use the native app and its separate UI checks for those claims.
