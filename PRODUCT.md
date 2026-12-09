# Monitor GPUI: press release and FAQ

Working backwards draft, September 25, 2026. It replaces the September 23 draft.
The press release is written as if on launch day. It is not a public announcement.
Brackets mark open decisions. Both quotes are drafts, and the quoted customer is hypothetical.

## At a glance

Developers learning GPUI lack a small, real app to study, because examples skip the hard parts and Zed's source is large.
Monitor GPUI 0.1 fills that gap with a native Mac activity monitor in under 2,000 lines of readable Rust.
It stays local and read-only, with no account, no process control, and no GPU or energy data.

## Press release

### Monitor GPUI shows what is using your Mac, in under 2,000 lines of Rust you can read

*A native activity monitor for developers who want to learn GPUI from an app they will keep open.*

**[City], [launch date].** Monitor GPUI 0.1 is available today for macOS.
It puts live CPU, memory, disk, and network charts above a searchable list of running processes.
It is also a complete example of GPUI, the GPU-accelerated UI framework behind the Zed editor.
The whole app is under 2,000 lines of Rust.
It runs locally, needs no account or API key, and builds with three commands.

Developers who want to learn GPUI hit a gap. Small examples show a button or a short list, then stop.
A real app must collect data without freezing input. It must keep a long list cheap to scroll.
It must redraw charts only when something changes.
Zed does all of this, inside a large codebase built for editing code rather than teaching.

Monitor GPUI is small enough to read and useful enough to keep open. Open it when your Mac feels slow.
Four charts show CPU, memory, disk reads and writes, and network traffic in and out.
Below them, each process has a row with CPU and memory use, a history chart for each, threads, PID, and user.
Click a column header to sort. Press ⌘2 to group helper processes under the app that owns them.
A browser and its helpers then become one row. Press ⌘F to search by name, PID, or user.
Press Space to freeze the list while you read it.
Click a row to see its parent process, owning app, and recent history. An app's details list its member processes.

Each feature teaches one GPUI idea, and the README walks through the source in seven steps.
A background task collects samples, so slow system calls stay off the UI thread.
The table builds only the rows on screen, so offscreen rows create no chart geometry.
The window redraws when new data arrives. There is no animation loop.
Fixture mode swaps live data for fixed synthetic data, so every experiment shows the same screen.
Interaction tests drive real clicks and typing in a headless GPUI window.

Watching your Mac should not slow it down.
We measured the optimized build in two 30-second idle runs on a 12-core Apple Silicon Mac with about 907 processes running.
It averaged 3.20% and 3.43% of one CPU core, and macOS charged it 240 MB of memory.
Pause stops sampling, and the 2-second and 5-second intervals sample less often.

"I wanted to learn GPUI from an app I would leave running every day," said fpcmotif, who built Monitor GPUI.
"Toy examples never showed me how to feed a window live data without freezing it.
Here every hard part is real, and the whole app still fits in an afternoon of reading."

"I followed the README's reading path over lunch, then added a sort column that afternoon," said Sam Rivera [hypothetical customer], a backend developer learning Rust UI.
"Later my laptop fan spun up. Monitor GPUI showed a browser helper at 90% CPU.
I knew exactly which code had drawn that row."

The source is at [github.com/fpcMotif/monitor-gpui](https://github.com/fpcMotif/monitor-gpui) under the [license] license.
It needs macOS, Apple's command-line developer tools, and Mise. From the repository folder, run:

```sh
mise trust
mise install
mise run run
```

Run `mise run fixture` to open the same window with synthetic data.

## Customer FAQ

### Who is Monitor GPUI for?

It is for Rust developers on a Mac who want to learn GPUI from a working app.
The dashboard should also make sense to someone who never opens the source.
Learning GPUI comes first. The monitor gives each lesson a real job.

### What do I need to run it?

You need a Mac with Apple's command-line developer tools and Mise.
Mise installs the pinned Rust 1.98.1 toolchain and build cache.
No account, API key, or cloud service is needed.
Version 0.1 has been verified only on macOS 27.0 on Apple Silicon.

### How do I find what is slowing my Mac?

1. Open the app. Live data appears without setup.
2. Check the CPU and memory charts at the top.
3. Click % CPU or RAM in the table header to sort by that resource.
4. Press ⌘2 if helper processes clutter the list.
5. Click the busiest row to see its parent, owning app, and recent history.
6. Press Space to pause, read the values, and press Space again to resume.

The app shows evidence for an investigation. It does not diagnose the cause of a slowdown.

### What does the window contain?

| Area | Contents |
| --- | --- |
| Toolbar | Processes or Apps, pause, view menu, chart toggle, refresh interval, search |
| Resource strip | CPU, memory, disk read and write, network received and sent, each with recent history |
| Table | Name, CPU, CPU history, RAM, RAM history, threads, PID or process count, user |
| Detail sheet | PID, parent, app, user, threads, CPU, memory, and history for one row; member processes for an app |
| Footer | Row count, system CPU, cores, uptime, history window, and data source |

Shortcuts are ⌘F for search, Space for pause, ⌘1 for Processes, ⌘2 for Apps, Escape to close menus and details, and ⌘Q to quit.

### How is this different from Activity Monitor?

Activity Monitor remains the better tool for detailed diagnosis, energy use, and quitting processes.
Monitor GPUI keeps a history chart on every row and groups helpers by app in one compact window.
Its main difference is that you can read and change all of its source.
It does not claim more accurate numbers than Activity Monitor.

### Will monitoring slow my Mac?

Collecting data and drawing charts both cost CPU and memory.
In two 30-second idle runs, the optimized build averaged 3.20% and 3.43% of one core.
Its memory footprint was 240 MB, and its resident memory peaked at 121.61 MiB.
That is one session on one Mac, not a guarantee. Pause stops sampling. Slower intervals sample less often.
Conditions are in [VERIFICATION.md](VERIFICATION.md). Raw samples are in `artifacts/performance-release-2026-12-08.txt` and `artifacts/performance-release-2026-12-08-run2.txt`.

### Does it send my data anywhere?

It has no account, telemetry, or cloud service. It reads process data on your Mac and shows it in the window.

### Can it quit or kill a process?

No. Version 0.1 only reads data. Use Activity Monitor or `kill` to stop a process.

### Why do some numbers differ from Activity Monitor?

Per-process CPU can exceed 100% when several cores are busy. System CPU is normalized across all cores.
Disk rates sum sysinfo volume counters. Shared APFS devices can be counted twice, and unavailable counters show as zero.
Network totals sum all interfaces and can include local or tunnel traffic.
Some protected processes hide their path or user.
Without root, macOS does not report CPU, memory, or threads for other users' processes, including root's.
Those cells show a dash instead of zero and sort last. So does an app with such a member.
Monitor GPUI does not copy Activity Monitor's accounting rules.

### What is not in version 0.1?

GPU use, energy attribution, process termination, process trees, alerts, saved history, and full settings are out.
Jev and AI features are also out. None of them is needed to learn the core GPUI architecture.

## Internal FAQ

### Why a developer, and not every Mac user?

Every Mac user would expect a signed, notarized download. Version 0.1 is built from source with Mise.
Only developers will do that, and developers also get the second benefit, readable source.
Reaching every Mac user is a packaging project, not a feature.

### What does the headline commit us to?

"Under 2,000 lines" is a promise to the reader, not a statistic.
On September 25, 2026, `wc -l src/*.rs` counts 1,985 lines. That leaves 15.
`src/ui.rs` holds 1,535 of them.
Before the next feature, decide: trim `src/ui.rs` to keep the promise, or change the headline.
The other commitments are idle CPU at or below 5% of one core, three setup commands, and local-only data.

### What must be true before this press release goes out?

| Launch requirement | Evidence needed | Status on December 8, 2026 |
| --- | --- | --- |
| Readers may legally copy and change the code | A license file in the repository | Missing. The GitHub repository is public with no license. |
| Launch revision is on `main` | Detail sheet, view menu, and design sync committed and pushed | Committed locally as `5dc305e3`, not on `main` and not pushed |
| Launch date, city, and license chosen | Filled brackets in this press release | Open |
| All checks pass on the launch revision | Recorded `mise run test` and `mise run check` output | Passed on `5dc305e3`: 11 interaction tests, 3 live probes, 26 of 26 design checks, Clippy. Run through the toolchain's `cargo`, because `mise run` fails on the local mbx configuration. |
| Idle overhead within 5% CPU and 512 MiB | `scripts/measure.sh` on the release build | Two runs passed on `5dc305e3`: 3.20% and 3.43% CPU, peak RSS 121.61 MiB |
| Input stays responsive while sampling and scrolling | Input-to-display latency under load | Not measured |
| Memory stays bounded over hours | Long run with process churn | Not verified |
| A learner completes the README exercise | Observed session: change a chart color, add a sort field, rerun checks | Pending |
| It works beyond one Mac | Runs on another macOS version or an Intel Mac | Only one Apple Silicon Mac verified, on macOS 27.0 and 27.3 |
| Accessibility and text input work | VoiceOver and IME checks | Not verified |

The four newer interaction tests cover row details, app members, closing details when a row hides, and the view menu.

### What matters most when decisions conflict?

Correct, understandable information comes first. Responsive interaction and low overhead follow.
Keep the implementation teachable, then improve visual fidelity within those limits.
A decorative effect does not justify continuous redraws or much more code.

### Which technical choices support the experience?

| Product need | Implementation | GPUI lesson |
| --- | --- | --- |
| Input stays responsive during collection | Collect system data on a background executor | Tasks and entity lifetimes |
| A long process list stays cheap | Render visible rows through a virtual list | Layout and list rendering |
| Charts do not grow without limit | Bound histories to 60 samples | State ownership and lifecycle |
| An idle window does no work | Request redraws only after state changes | Entity updates and notification |
| UI experiments repeat exactly | Provide explicit synthetic fixture data | Separating presentation from collection |
| Setup repeats on any Mac | Pin Rust and mbx through Mise | Reproducible project commands |

### What are the main risks?

`gpui-kit` is pinned to exactly 0.6.6. The README already records one GPUI version mismatch, with gpui-agent.
Each upgrade can break the reading path, so recheck the README steps after it.

The visual design closely follows Reaper Monitor. The project contains no Reaper code or branding assets.
The name, screenshots, and launch page must not suggest a connection to Reaper.

A React Native macOS port exists on the `codex/react-native-legend-migration` branch.
If that port replaces GPUI, this press release no longer describes the product.

### What happens after launch?

Measure input latency under load and memory over a long run before making stronger performance claims.
Watch one learner follow the README exercise.
Choose one small improvement from that evidence, and verify it before choosing another.
A new feature must name a concrete monitoring benefit or a specific GPUI lesson.

## Method

Amazon writes a launch press release and FAQ before building, so the team agrees on the customer experience first.
This draft follows that format.
The press release runs headline, subheading, summary, problem, solution, leader quote, customer quote, and how to start.
Source: [Amazon's explanation of its working backwards process](https://www.aboutamazon.com/news/workplace/an-insider-look-at-amazons-culture-and-processes).
