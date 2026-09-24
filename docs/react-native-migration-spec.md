# React Native macOS migration with Legend List and Legend State

## Problem Statement

The current macOS monitor uses Rust and GPUI. The user wants a React Native implementation based on Legend's performance techniques.
The migration must preserve useful monitoring behavior while making its responsiveness and resource costs measurable.
Changing frameworks alone does not establish a speed improvement.

The working checkout includes uncommitted dashboard, detail-sheet, view-mode, and design-system improvements.
Those behaviors belong to the migration baseline, alongside the committed prototype.

## Solution

Build a native React Native macOS dashboard with Legend List and Legend State.
Preserve local metrics, compact styling, application grouping, charts, controls, details, and keyboard interaction.
Keep the existing application available until behavior and performance comparisons pass.

Use the seven requested Legend repositories as implementation references.
Apply their current List and State skills, checking APIs against the dependencies actually selected.
Compare release applications under identical workloads before describing the new application as faster.

## User Stories

1. As a Mac user, I want native startup without accounts, so that I can investigate immediately.
2. As a Mac user, I want live CPU usage, so that I can identify busy periods.
3. As a Mac user, I want memory usage, so that I can see available capacity.
4. As a Mac user, I want disk activity, so that I can investigate storage workloads.
5. As a Mac user, I want network activity, so that I can investigate transfers.
6. As a Mac user, I want recent system charts, so that short spikes remain visible.
7. As a Mac user, I want process rows, so that I can compare resource consumers.
8. As a Mac user, I want grouped applications, so that helper processes remain understandable.
9. As a Mac user, I want name searches, so that I can find an application quickly.
10. As a Mac user, I want PID and user searches, so that I can investigate specific processes.
11. As a Mac user, I want clear empty results, so that failed searches remain understandable.
12. As a Mac user, I want sortable CPU and memory columns, so that I can locate large consumers.
13. As a Mac user, I want name, thread, and PID sorting, so that I can inspect other relationships.
14. As a Mac user, I want sort reversal, so that I can inspect both extremes.
15. As a Mac user, I want process histories, so that I can distinguish spikes from sustained activity.
16. As a Mac user, I want process details, so that I can inspect available metadata.
17. As a Mac user, I want application members, so that I can inspect individual helpers.
18. As a Mac user, I want stable selection during updates, so that changing rankings do not change my target.
19. As a Mac user, I want click and Escape dismissal, so that I can close details quickly.
20. As a Mac user, I want pause and resume, so that I can read changing values.
21. As a Mac user, I want selectable intervals, so that I can control monitoring overhead.
22. As a Mac user, I want interval changes to reset histories, so that chart timing remains honest.
23. As a Mac user, I want chart visibility controls, so that I can simplify the table.
24. As a Mac user, I want All, Memory, and Processes views, so that I can focus my investigation.
25. As a keyboard user, I want existing shortcuts, so that familiar navigation continues working.
26. As a Mac user, I want smooth scrolling during sampling, so that large lists remain usable.
27. As a Mac user, I want recycled rows to retain correct identities, so that details never target another process.
28. As a Mac user, I want explicit unavailable values, so that missing telemetry never appears authoritative.
29. As a Mac user, I want responsive resizing and readable controls, so that window changes preserve usability.
30. As an accessibility user, I want named controls and keyboard focus, so that I can operate the dashboard.
31. As a Mac user, I want bounded resource use, so that monitoring does not become another workload.
32. As a Mac user, I want collection to stop on quit, so that monitoring leaves no orphaned worker.
33. As a developer, I want deterministic fixtures, so that behavior changes can be reproduced.
34. As a developer, I want pinned dependencies and commands, so that another checkout can reproduce the build.
35. As a developer, I want matched release measurements, so that speed claims have inspectable evidence.
36. As a developer, I want the GPUI baseline preserved, so that migration regressions remain comparable.

## Implementation Decisions

- Target macOS first. React Native means native desktop rendering, with TypeScript for the application UI.
- Replace GPUI presentation. Retain the Rust collector initially behind a narrow native boundary, preserving current metric semantics.
- Rust removal is not required for this UI migration. JavaScript cannot directly replace protected macOS system APIs.
- Preserve the current snapshot fields, optional metadata, units, grouping rules, and CPU normalization.
- Use PID plus process start time for process identity. Never use array position or PID alone.
- Give application groups stable identity independent of member ordering. Detect same-name grouping collisions explicitly.
- Separate metric collection, snapshot delivery, canonical state, derived row order, and native presentation.
- Keep one collector outside the JavaScript rendering thread. Serialize collection; never overlap sampling requests.
- Define start, pause, resume, interval, snapshot, failure, and shutdown operations at the native boundary.
- Include protocol version, sequence, and monotonic sample timing. Reject malformed or stale deliveries at that boundary.
- Bound queued delivery. Coalesce superseded complete snapshots rather than replaying an unlimited backlog.
- Do not resend every historical point each tick. Maintain bounded histories from accepted snapshots.
- Pause stops collection, not merely rendering. Stop delivery and release native resources when the application exits.
- Preserve explicit fixture mode and deterministic timestamps. Synthetic data must remain visibly identified.
- Keep histories to 60 samples. Remove expired identities and clear histories when the interval changes.
- Use Legend State for canonical metrics and shared controls. Batch each accepted sample into one coherent update.
- Keep ordered row keys separate from keyed metrics. Replace the key array only when membership or ordering changes.
- Subscribe inside small row or cell consumers. Use field-level selectors rather than reading the complete store in the dashboard.
- Use the selected State version's supported APIs. Current v3 guidance favors `useValue` and discourages new deprecated aliases.
- Use Legend List's React Native entrypoint and stable `keyExtractor`, `renderItem`, sizing callbacks, and configuration objects.
- Enable recycling only after row state, animations, subscriptions, and cleanup follow item identity correctly.
- Keep persistent selection outside recycled views. Reset transient state with supported recycling hooks where necessary.
- Preserve current compact row geometry. Use fixed-size layout only when the complete row extent is actually fixed.
- Render expensive charts only within the mounted viewport buffer. Avoid a permanent animation loop.
- Avoid whole-list `extraData` invalidation for sampling or selection. Use it only when every mounted row truly changes.
- Do not use changing React keys to refresh the list. Do not hide necessary updates behind an incomplete equality comparator.
- Keep scroll offset stable during automatic resource reordering. Explicit search, sort, or dataset changes return to the top.
- Preserve selection by identity across sorting. Clear details when the selected identity disappears or the dataset changes.
- Start with the default render buffer. Tune it only after measuring row cost, blanking, and memory.
- Evaluate Motion only for short interaction transitions. Respect reduced motion and avoid animating every metric update.
- Treat Photos as desktop integration evidence, not a version-compatible template. Its List imports and State hooks need rechecking.
- Evaluate Frame as an optional host during the compatibility milestone. Its checkout identifies itself as experimental.
- The default fallback is direct React Native macOS with a minimal native collector adapter.
- A Frame adoption decision requires a real native build, working collection, keyboard behavior, packaging, and shutdown verification.
- A helper process, if chosen, requires bounded framing, readiness, crash handling, and parent-death cleanup.
- Frame's documented abrupt-crash cleanup limitation on macOS must not silently become an orphaned monitoring service.
- Pin a mutually compatible React Native macOS, React, Legend List, Legend State, and chart-rendering dependency set.
- Research checkout versions are references, not proven release selections. Check registry availability before locking dependencies.
- Preserve Mise workflows and use Bun for JavaScript dependency management. Keep research clones outside the application dependency graph.
- Preserve upstream licenses. Do not vendor entire Legend applications into the monitor.

### Delivery sequence

1. Record the dirty GPUI baseline and capture fresh release behavior and performance evidence.
2. Prove the native host, Legend List, chart surface, and collector boundary in one small fixture dashboard.
3. Pin the successful stack and add deterministic fixtures through the same application entrypoint.
4. Port toolbar, charts, table, details, grouping, views, shortcuts, and metrics in behavior-sized increments.
5. Prove identity, recycling, pause, shutdown, and bounded-history behavior before performance tuning.
6. Run matched release comparisons, fix measured bottlenecks, and document remaining limitations.
7. Switch the default launch path only after acceptance passes. Keep baseline reproduction available.

## Testing Decisions

- The user confirmed the boundary: the real macOS application with deterministic metrics fixtures and release-build performance comparisons.
- Prefer one application E2E entrypoint. Select fixture or live collection at the existing metrics boundary.
- Write each behavior test first and observe its intended failure before implementing that behavior.
- Assert visible values, ordering, interactions, and lifecycle outcomes. Avoid tests that merely inspect React component structure.
- Existing GPUI fixture flows provide behavioral references for search, grouping, sort reversal, details, pause, intervals, and views.
- Existing design checks provide geometry and color references. Existing live probes provide the collection smoke-test precedent.
- Port those scenarios to native macOS automation. GPUI-specific test APIs cannot execute against React Native.
- Choose a driver only after it drives the actual macOS window successfully. Browser-only or mobile-only evidence is insufficient.

| Failure mode | Required application-level evidence |
| --- | --- |
| Startup or native integration fails | Release app opens without Metro and displays a live sample |
| Search, views, grouping, or sort changes meaning | Fixture-driven controls produce independently specified rows and values |
| Details target another process after recycling | Scroll, reorder, delete, and reuse a PID; verify identity and detail values |
| Recycling leaks transient state | Reuse containers repeatedly; verify selection, hover, charts, and subscriptions |
| Collection continues while paused | Capture native collection activity and verify no new collection after pause settles |
| Interval changes misrepresent history | Change intervals and verify cleared timelines and correct new spacing |
| Delivery backlog or stale events corrupt state | Drive delayed and out-of-order fixture events; verify latest valid state |
| Collector failure becomes misleading zero data | Inject failure through the fixture provider and verify explicit unavailable state |
| Fast scrolling blanks or stalls | Record repeated flings, direction changes, large jumps, and simultaneous sampling |
| Window resizing breaks layout | Drive compact and expanded windows; verify controls, rows, and details remain usable |
| Keyboard or accessibility controls fail | Drive shortcuts and focus; inspect accessible names and actions |
| Process churn leaks memory or identity | Run a 30-minute churn fixture with repeated plateau populations and verify retained-state bounds |
| Shutdown leaks a collector | Close or terminate the app and verify collection resources and helper processes exit |

Native protocol isolation tests are justified only if framing, races, or malformed input cannot be diagnosed through this boundary.
They supplement the real-provider application check rather than replacing it.

### Performance acceptance

- Establish a fresh GPUI release baseline from the actual starting source, including the inherited uncommitted improvements.
- Compare the same Mac, window size, display refresh rate, sampling interval, chart settings, and fixture sequences.
- Use 1,000, 10,000, and 50,000 synthetic rows for scaling. Label them as stress fixtures, not actual process counts.
- Measure visible idle, continuous scrolling, active search, repeated sorting, paused state, and process churn separately.
- Use at least five measured interaction runs after warm-up. Alternate application order and retain raw results.
- Record input-to-visible latency, frame times, dropped frames, blank content, startup time, CPU, RSS, and native delivery cost.
- Diagnostic render counts explain causes; optimized uninstrumented runs establish user-facing performance.
- Proposed responsiveness gates: p95 frame time within one display interval and p95 input-to-visible latency below 100 ms.
- Require no observed blank content during the scripted scroll scenarios. Record the measurement method and resolution.
- Retain the existing live-idle ceilings: average CPU below 5% of one core and peak RSS below 512 MiB.
- Include native helper CPU and RSS in totals. A split process architecture must not hide collection costs.
- Require retained histories and subscriptions to stay bounded during the churn run, including after populations return to baseline.
- Publish comparative results and variation. Claim an improvement only when it exceeds observed run-to-run noise.
- If the React Native build is slower, report that result and leave migration acceptance incomplete until explicitly reconsidered.
- Each E2E run records its exact command, revision plus dirty-source hashes, toolchain, fixtures, assertion output, and flow video.
- Backend lifecycle checks leave rerunnable scripts that exit unsuccessfully on mismatches.

## Out of Scope

- Windows, Linux, mobile, and web releases.
- GPU and energy telemetry, process termination, process trees, alerts, and historical databases.
- Cloud services, accounts, synchronization, analytics, and AI integrations.
- Reproducing Legend Photos features, its plugin framework, or Legend's entire application architecture.
- Adding Motion or Frame solely because they were researched.
- Claiming exact Activity Monitor accounting, full Reaper parity, or an unmeasured speed advantage.
- Deleting the Rust collector merely to make the codebase exclusively TypeScript.
- App Store distribution and public release infrastructure.

## Further Notes

Preparation created `codex/react-native-legend-migration` from commit `79bfc51603e7179e2afee22dfff98b5a661e662d`.
Existing modifications remain intact and uncommitted. The branch alone does not checkpoint those modifications.

The September 23 verification document reports 4.47% CPU and 137.81 MiB peak RSS during one 30-second run.
That historical result is not a matched benchmark for the current dirty checkout or the proposed application.
This preparation has not built React Native or verified runtime compatibility.

### Researched upstream snapshots

All seven repositories were cloned with their Git history into the local Legend reference directory.

| Repository | Inspected revision | Role |
| --- | --- | --- |
| [Legend List](https://github.com/LegendApp/legend-list) | `212bc13e9ef43cabbae535484311961ad8c20c67` | Virtualization, recycling, layout, invalidation |
| [Legend State](https://github.com/LegendApp/legend-state) | `23b5ddeb87598082987aa475dee1586d54328034` | Observable ownership and narrow subscriptions |
| [Legend Motion](https://github.com/LegendApp/legend-motion) | `cf6d967e1501af934cc5966d1269ed306fd4b4fc` | Optional bounded transitions |
| [Legend Photos](https://github.com/LegendApp/legend-photos) | `e0e3d0094a12dc4e13be767c9fb6aadecc2aa929` | Native macOS application and recycled list example |
| [Legend Frame](https://github.com/LegendApp/legend-frame) | `91f5589e0f4a5ba7ec385d5ebf31d85ee7fba64a` | Experimental host and helper lifecycle reference |
| [Legend Docs](https://github.com/LegendApp/legend-docs) | `dfc826fb96b3c08d02e0035662bed839bccc98ec` | Versioned List and State performance guidance |
| [Legend Skills](https://github.com/LegendApp/legend-skills) | `5a4be517989496d0bc59520a93976360dd1bff51` | List and State implementation practices |

Use pinned source and types when examples, skills, and documentation disagree.
Research snapshots currently describe List 3.4.0 and State 3.0.0-beta.48; neither is an installed application dependency.
