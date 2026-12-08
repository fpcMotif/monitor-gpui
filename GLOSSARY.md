# Monitor GPUI

A native Mac activity monitor that doubles as a readable GPUI example.
It shows live system resources and the processes using them.

## Language

### What the table lists

**Process**:
One running program, identified by its PID together with its start time.
_Avoid_: task, job

**App**:
The group of processes whose executables live inside the same `.app` bundle.
_Avoid_: application group, bundle

**Readable process**:
A process whose resources macOS lets the app read without root, which means one the current user owns.
Only its open-file count is known for any other process.
_Avoid_: own process, accessible process

**Member process**:
A process that belongs to an app.
_Avoid_: helper, child (a member need not be a child of the app's main process)

**Resource**:
A measured quantity a process or the system uses, such as CPU, memory, or disk traffic.
_Avoid_: metric, stat

**Memory**:
The physical memory the system charges to a process, which is what Activity Monitor calls Memory.
_Avoid_: RAM, resident memory (only the part that happens to be in RAM right now)

**Peak memory**:
The largest Memory value a process has reached since it started.
_Avoid_: max memory, high-water mark

**Idle wakeup**:
One time a process pulled the processor out of its idle state.
_Avoid_: wakeup (alone), interrupt wakeup (a different count)

**CPU time**:
The total processor time a process has used since it started.
It divides into **user time**, spent running the process's own code, and **system time**, spent by the kernel working for it.
_Avoid_: runtime, uptime

**History**:
The recent samples of one resource for one process, app, or the whole system.
_Avoid_: timeline, trend

### Looking closer

**Inspector**:
The right-side panel that shows everything known about one selected process or app.
_Avoid_: detail sheet, detail panel, popup

**App split**:
How an app's member processes add up to the app's total for a resource.
_Avoid_: composition, breakdown
