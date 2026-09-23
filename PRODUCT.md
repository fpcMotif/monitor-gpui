# Monitor GPUI working backwards document

Status: proposed product definition for the first learning milestone.
Written September 23, 2026. The prototype already exists; this document guides further work.
The launch announcement below describes the intended experience. It does not announce a public release.

## Proposed launch announcement

### See what is using your Mac, in one compact dashboard

Monitor GPUI helps Mac users identify busy applications and understand recent changes in system activity.
It puts CPU, memory, disk activity, network activity, and a process list in one native window.

When a Mac feels slow, a single utilization number rarely explains what changed.
A busy application may contain several helper processes. A brief spike may disappear before the user finds it.
Monitor GPUI brings application grouping and recent history into the same view.

Users open the dashboard, check the resource charts, and sort applications by CPU or memory usage.
They can search for an application, inspect its processes, and pause updates to read a changing list.
Short histories help distinguish a brief spike from sustained activity.

The interface stays compact and readable. Charts support investigation without turning the window into a wall of graphs.
Users can hide row charts or choose a slower sampling interval.
Low monitoring overhead is part of the product promise and must be measured on the running application.

Monitor GPUI is also a small, inspectable Rust project for learning GPUI.
Its source connects real system data to entities, background tasks, virtual lists, and custom chart rendering.
A fixture mode lets learners experiment with the interface using repeatable data.

The first milestone runs locally on macOS. It needs no account or API key.
Users can build and run it through the project's Mise commands.
Public distribution, pricing, and a release date are undecided.

## Customer FAQ

### Who is this for?

The first user is a Mac developer who wants to understand resource use while learning native Rust UI development.
The dashboard should also be understandable without reading its source.
Learning GPUI is the project's primary purpose; useful monitoring gives those lessons a concrete application.

### What problem should it solve first?

Help someone answer two questions within one window.

- Which application or process is using the most CPU or memory right now?
- Is its recent usage steady, rising, or briefly spiking?

The app provides evidence for investigation. It does not automatically diagnose the cause of every slowdown.

### What does the main screen contain?

| Area | What the user sees | Why it belongs |
| --- | --- | --- |
| Toolbar | Processes/Apps, pause, chart visibility, refresh interval, search | Control the investigation without leaving the dashboard |
| Resource strip | CPU, memory, disk I/O, network I/O and recent history | Establish the system's current activity |
| Main table | Name, CPU, memory, histories, threads, PID, user where available | Find and compare resource consumers |
| Footer | Process count, sampling state, system summary | Explain what the current view represents |

The initial visual reference is Reaper Monitor's dense, dark dashboard.
Preserve its readable hierarchy and compact spacing while keeping the first milestone small.
Matching every Reaper control or pixel is not an acceptance requirement.

### What is the main user journey?

1. Open the app and see live system activity without setup.
2. Check whether CPU or memory usage is high.
3. Sort the table by that resource to find the largest consumers.
4. Switch to Apps when helper processes make the list difficult to understand.
5. Search for an application and inspect its recent usage.
6. Pause to read values, then resume monitoring.

### Why use this alongside Activity Monitor or Reaper?

This project's value is an understandable GPUI implementation of a useful native dashboard.
It does not yet establish superior accuracy, speed, or diagnostic coverage over those applications.
Existing tools remain appropriate for detailed diagnosis and operating-system actions.

### Will monitoring make the Mac slower?

Collecting data and drawing charts have costs. The design must keep them visible and bounded.
The default interval is one second, with slower options and pause available.
Efficiency claims require optimized-build measurements with documented conditions.

### Does it upload process information?

The monitoring flow collects and displays local system data without requiring a cloud service.
Cloud analysis, accounts, and telemetry are outside this milestone.

### What will it deliberately leave out?

GPU utilization, energy attribution, process termination, process trees, alerts, historical storage, and full settings parity are deferred.
Jev and AI integrations are also deferred. None is necessary to learn the core dashboard architecture.

## Internal FAQ

### What matters most when decisions conflict?

Correct, understandable information comes first. Responsive interaction and low overhead follow.
Keep the implementation teachable, then improve visual fidelity within those constraints.
A decorative effect does not justify continuous redraws or substantially more code.

### Which technical choices support the experience?

| Product need | Implementation direction | GPUI lesson |
| --- | --- | --- |
| Input remains responsive during collection | Collect system data on a background executor | Tasks and entity lifetimes |
| A long process list stays inexpensive | Render visible rows through a virtual list | Layout and list rendering |
| Charts do not accumulate unlimited data | Bound histories to 60 samples | State ownership and lifecycle |
| Idle UI avoids continuous animation | Request redraws after state changes | Entity updates and notification |
| UI experiments remain reproducible | Provide explicit synthetic fixture data | Separating presentation from collection |
| Setup remains repeatable | Pin Rust and mbx through Mise | Reproducible project commands |

### How will we know the first milestone succeeds?

| Requirement | Evidence required | Current status |
| --- | --- | --- |
| Live metrics reach the real app | Binary probe and native window inspection | Observed |
| Search, grouping, sorting, pause, and chart controls work | Repeatable GPUI interaction checks | Five total tests pass, including the live probe |
| The dashboard looks coherent | Inspect native UI and fixture images | Observed; full visual parity is unclaimed |
| Monitoring overhead stays within the initial limits | Visible release app, one-second updates, recorded CPU/RSS run | One 30-second run passed |
| Interaction stays responsive under load | Measure input-to-display latency while sampling and scrolling | Not measured yet |
| Memory remains bounded over time | Longer runtime with process churn | Not verified yet |
| A learner can understand a small change | Follow the README, alter one visible behavior, rerun checks | Learning path documented; user exercise pending |

The initial overhead ceilings are 5% average CPU of one core and 512 MiB peak RSS.
The recorded release run averaged 4.47% CPU and peaked at 137.81 MiB RSS.
These are an early baseline, not a claim that the dashboard is the fastest or most efficient available.
Conditions and artifacts are in [VERIFICATION.md](VERIFICATION.md).

### Which limitations affect trust in the numbers?

Some protected processes expose incomplete metadata.
Disk counters may double-count shared APFS devices, while unavailable counters can appear as zero.
Network totals can include tunnel and local traffic.
Per-process CPU can exceed 100%; system CPU is normalized across all cores.
These limitations must remain documented until the underlying collection supports stronger guarantees.

### What should happen before adding more features?

Use this description to evaluate the current dashboard with its intended learner.
Then measure interaction latency and longer-running memory behavior before making stronger performance claims.
Choose one small improvement supported by that evidence, and complete its verification before choosing another.
New features should explain either a concrete monitoring benefit or a specific GPUI lesson.

## Method reference

Amazon describes PR/FAQ as a proposed launch announcement paired with questions about the customer experience.
This document adapts that method to a local learning project.
Source: [Amazon's explanation of its working backwards process](https://www.aboutamazon.com/news/workplace/an-insider-look-at-amazons-culture-and-processes).
