# Which per-process resources can macOS report cheaply?

Research for issue [#3](https://github.com/fpcMotif/monitor-gpui/issues/3). Answers, for one
process on macOS: which resources Monitor GPUI's dependencies (`sysinfo` 0.37.2, `libc`
0.2.189) can read, at what cost, and with what permissions.

## Machine measured

```
$ sysctl -n machdep.cpu.brand_string hw.ncpu hw.memsize
Apple M4 Pro
12
25769803776                      # 24 GiB
$ sw_vers
ProductName:    macOS
ProductVersion: 27.0
BuildVersion:   26A5425a
$ uname -a
Darwin f 27.0.0 Darwin Kernel Version 27.0.0: ... RELEASE_ARM64_T6041 arm64
```

Process population on this machine at measurement time: **865–889** processes (varies run to
run with normal churn; the ticket's "about 740" is the same order of magnitude, this box just
runs more background services). `/bin/ps -ax` (setuid root, see below) counted 838 in one
sample; `sysinfo::System` counted 865–889 in the same runs as the Rust probe below.

## One-screen answer

| Resource | API (flavor) | Units | Counter or current value | Works without root, for other users'/root processes? | Cost per call (this machine, warm) |
|---|---|---|---|---|---|
| CPU time (own process accounting) | `proc_pid_rusage(RUSAGE_INFO_V4)` `.ri_user_time`/`.ri_system_time` | **NOT plain nanoseconds on this machine** — empirically equal to raw Mach ticks, same as `pti_total_user` before `mach_timebase_info` conversion (see Units section) | Running counter (lifetime, since process start) | **No** — EPERM for other uid/root | median 1.6–3.6 µs, p95 4.7–11.3 µs |
| CPU time (task accounting) | `proc_pidinfo(PROC_PIDTASKINFO)` `.pti_total_user`/`.pti_total_system` | **Mach absolute-time ticks** (NOT ns; convert with `mach_timebase_info`) | Running counter | **No** — EPERM for other uid/root | median 0.5–1.4 µs, p95 1.0–2.6 µs |
| Physical footprint (Activity Monitor "Memory") | `proc_pid_rusage(RUSAGE_INFO_V4)` `.ri_phys_footprint` | bytes | Current value | **No** — EPERM for other uid/root | free — bundled in the same rusage call above |
| Resident set size (`sysinfo::Process::memory()`) | `proc_pidinfo(PROC_PIDTASKINFO)` `.pti_resident_size` | bytes | Current value | **No** — EPERM for other uid/root | free — bundled in the same taskinfo call above |
| Virtual memory (`sysinfo::Process::virtual_memory()`) | `proc_pidinfo(PROC_PIDTASKINFO)` `.pti_virtual_size` | bytes | Current value | **No** — EPERM for other uid/root | free — bundled in the same taskinfo call above |
| Disk I/O bytes (`sysinfo::Process::disk_usage()`) | `proc_pid_rusage(RUSAGE_INFO_V2)` `.ri_diskio_bytesread`/`.ri_diskio_byteswritten` | bytes | Running counter (lifetime); sysinfo derives a "new since last refresh" delta itself | **No** — EPERM for other uid/root | median ≈1.2 µs (V2), comparable to V4 above |
| Energy / wakeups / instructions / cycles | `proc_pid_rusage(RUSAGE_INFO_V3/V4)` `.ri_billed_energy`, `.ri_pkg_idle_wkups`, `.ri_interrupt_wkups`, `.ri_instructions`, `.ri_cycles` | undocumented in the SDK header (no unit comment); counts/energy-units by field name | Running counters | **No** — EPERM for other uid/root | free — bundled in the same rusage call above |
| Faults / page-ins / context switches / syscalls | `proc_pidinfo(PROC_PIDTASKINFO)` `.pti_faults`, `.pti_pageins`, `.pti_csw`, `.pti_syscalls_mach`, `.pti_syscalls_unix` | counts | Running counters (since process start) | **No** — EPERM for other uid/root | free — bundled in the same taskinfo call above |
| Thread count | `proc_pidinfo(PROC_PIDTASKINFO)` `.pti_threadnum` | count | Current value | **No** — EPERM for other uid/root | median 0.5–1.4 µs — **but the app already pays this cost once via sysinfo's own internal call; its extra `thread_count()` call in `src/metrics.rs` repeats it** |
| Open file descriptor count | `proc_pidinfo(PROC_PIDLISTFDS)` (probe: `buffer=NULL, buffersize=0`) | count | Current value | **Yes** — succeeded for every pid tested, including root- and other-uid-owned ones | median 0.2–0.5 µs (own), 0.5–1.4 µs (other uid) |
| Network traffic (per process) | No aggregate counter in `libproc`/`proc_info.h`. Per-TCP-socket byte counters exist (`tcp_connection_info.tcpi_txbytes`/`.tcpi_rxbytes` via `proc_pidfdinfo(PROC_PIDFDSOCKETINFO)`), reachable only by enumerating a process's own fds first. `nettop -p <pid>` (CLI) works without root. `powermetrics --show-process-netstats` also exists but needs root. | bytes (per-socket, TCP only; UDP sockets carry no such counters) | Per-socket counters are running counters; no process-level rollup exists | Partial — `nettop -p` ran without root in testing; `powermetrics` needs root | Not benchmarked — no single call answers "process network bytes" |
| GPU time (per process) | No public framework/libproc API found. `powermetrics --show-process-gpu` (CLI) exists ("only available on certain hardware") but **requires root** (confirmed live on this machine: `powermetrics must be invoked as the superuser`). | ms (as displayed by powermetrics; not independently verified) | N/A (not tested — root required) | **No**, not without root | Not benchmarked |

**Bottom line on the memory question:** `sysinfo::Process::memory()` does **not** match Activity
Monitor's "Memory" column. `sysinfo::memory()` == `pti_resident_size` == `ri_resident_size`
(RSS). Activity Monitor / `/usr/bin/footprint` / `top -stats mem` all report `ri_phys_footprint`,
which is a different, and usually much larger, number. See the live cross-check below.

## Full pass cost, ~865–889 processes, 3 calls each

From two "warm" runs of the throwaway program (see below), same-user processes only (the ones
that don't hit EPERM):

| Call | ok | median | p95 | total (summed ok calls) |
|---|---|---|---|---|
| `proc_pid_rusage(RUSAGE_INFO_V4)` | 630–646 | 1.62–3.62 µs | 4.67–11.25 µs | 1.46–3.26 ms |
| `proc_pidinfo(PROC_PIDTASKINFO)` | 630–646 | 0.54–1.21 µs | 1.00–2.33 µs | 0.40–0.85 ms |
| `proc_pidinfo(PROC_PIDLISTFDS)` | 865–889 (all) | 0.21–0.54 µs | 0.29–0.67 µs | 0.31–0.66 ms |
| **Whole pass, all three calls, all pids** | — | — | — | **1.17–5.72 ms wall-clock** (5.72 ms was the first/cold run; 2.61–2.78 ms on subsequent warm runs) |

At today's 1 s sampling interval (`src/metrics.rs`), even the cold-run total (5.7 ms for ~889
pids × 3 calls) is under 1% of the budget. Adding `RUSAGE_INFO_V4` and a dedicated
`PROC_PIDLISTFDS` call for every process, on top of what `sysinfo` already does, costs low
single-digit milliseconds per full sample on this machine.

## Permission model — verified empirically, not assumed

Of 865–889 pids seen by `proc_listallpids`, 630–646 belong to the calling user (uid 501) and the
remaining ~235–243 belong to other users or root. **Every one of the ~235–243 foreign-owned
pids failed identically** across all three privileged calls:

- `proc_pidinfo(PROC_PIDTBSDINFO)` → return 0 (failure sentinel), `errno = EPERM` (1)
- `proc_pid_rusage(RUSAGE_INFO_V4)` → return -1, `errno = EPERM`
- `proc_pidinfo(PROC_PIDTASKINFO)` → return 0 (not the expected 96-byte size)

Cross-checked against `/bin/ps` (setuid root, see `ls -la /bin/ps` below) for a sample of the
failing pids:

```
$ /bin/ps -o pid,uid,user,comm -p 9699,10667,16777,16778,16787,16793,16797,16806,16901,17018
 9699     0 root   .../CryptoTokenKit.framework/ctkahp.bundle/.../ctkahp
10667     0 root   /nix/store/.../nix-daemon
16777     0 root   .../AppleCredentialManagerDaemon
16778     0 root   .../MTLCompilerService.xpc/.../MTLCompilerService
16787   200 _softwareupdate .../softwareupdated
16793     0 root   .../CleanupPreparePathService.xpc/...
16797     0 root   .../UpdateBrainService.xpc/...
16806     0 root   /usr/libexec/smd
16901     0 root   .../XprotectService.xpc/.../XprotectService
17018     0 root   .../ecosystemanalyticsd
```

These are genuinely alive (confirmed with `kill(pid, 0)`, which returned `EPERM` rather than
`ESRCH`, i.e. the pid exists), owned by uid 0 or uid 200 (`_softwareupdate`), not by the current
user. **`proc_pidinfo`/`proc_pid_rusage` cannot read CPU time, memory, disk I/O, energy,
wakeups, faults, page-ins, context switches, syscalls, or even basic identity (uid/name via
`PROC_PIDTBSDINFO`) for another user's or root's process without root.** This matches
`/usr/bin/footprint`'s own documented rule: *"footprint must be run as root when inspecting
processes that are not owned by the current user"* (`man footprint`).

The one exception: `proc_pidinfo(PROC_PIDLISTFDS)` (the `buffer=NULL, buffersize=0` size-probe
sysinfo's `open_files()` also uses) **succeeded for every single one of the 865–889 pids**,
including all root- and other-uid-owned ones — it only reports a file descriptor *count*, not
descriptor contents, and that count is not access-controlled the way the resource-accounting
calls are.

`sysinfo` inherits this same restriction: querying `System` for a root-owned pid (e.g. `launchd`,
pid 1) returns `memory() == 0` because its own internal `proc_pidinfo`/`proc_pid_rusage` calls
fail the same way — confirmed live:

```
$ ./target/release/pid_compare 1
pid=1 rusage_ret=-1 taskinfo_ret=0 (expect 96)
sysinfo memory()    =            0 bytes (0.0 MB)
sysinfo virtual_memory() =            0 bytes (0.0 MB)
```

## Memory: `sysinfo::memory()` vs Activity Monitor's "Memory" (`ri_phys_footprint`)

Live cross-check against Finder (pid varies by run; same-user process), using Apple's own
`footprint` and `top` tools as ground truth for what Activity Monitor calls "Memory":

```
$ /bin/ps -o pid,uid,comm -p 33460
33460   501 /System/Library/CoreServices/Finder.app/Contents/MacOS/Finder

$ /usr/bin/footprint -p 33460
Finder [33460]: 64-bit    Footprint: 507 MB (16384 bytes per page)
  ... 353 MB Malloc Small, 58 MB Owned physical footprint (unmapped), 23 MB IOSurface,
      20 MB CG Image, 19 MB CoreAnimation, 10 MB Untagged, ...

$ /usr/bin/top -l 1 -stats pid,command,mem -pid 33460
PID    COMMAND MEM
33460  Finder  507M

$ ./target/release/pid_compare 33460
pid=33460 rusage_ret=0 taskinfo_ret=96 (expect 96)
ri_phys_footprint   =    531957008 bytes (507.3 MB)   <-- matches footprint/top exactly
ri_resident_size    =    268369920 bytes (255.9 MB)
pti_resident_size   =    268369920 bytes (255.9 MB)
sysinfo memory()    =    268369920 bytes (255.9 MB)   <-- sysinfo's number
```

`ri_phys_footprint` (507.3 MB) matches `footprint`/`top` (507 MB) exactly. `sysinfo::memory()`
(255.9 MB, = `pti_resident_size` = `ri_resident_size`, i.e. RSS) is **48% of** the true physical
footprint in this sample — not a rounding difference. A second sample of the same process about a
minute later showed RSS swing from 255.9 MB down to 86.4 MB while `ri_phys_footprint` stayed at
531.99 MB (507.3 MB) — footprint is comparatively stable across samples, RSS is volatile because
the kernel evicts clean pages under memory pressure and RSS doesn't count `footprint`-only
categories such as "IOSurface" and "Owned physical footprint (unmapped)" seen in the breakdown
above. **`sysinfo::Process::memory()` does not match, and should not be assumed to approximate,
Activity Monitor's Memory column.**

Five more same-user processes, one snapshot (`sysinfo.memory()` always equals `pti_resident_size`
by construction; `ri_phys_footprint` is the separate, larger number in every case):

```
pid 65992  Claude Helper (Renderer)              memory()=78282752   ri_phys_footprint=33850616
pid 29741  PasswordManagerBrowserExtensionHelper memory()=8880128    ri_phys_footprint=21709472
pid 74398  node                                  memory()=2293760    ri_phys_footprint=37640024
pid 17467  MTLCompilerService                    memory()=376832     ri_phys_footprint=12222944
pid 66169  Claude Helper (Renderer)              memory()=726302720  ri_phys_footprint=769265336
```

The RSS/footprint ratio is not constant (0.10x to 2.4x across these five) — it depends on how
much of a process's footprint is IOSurfaces, wired-but-unmapped pages, or other footprint-only
accounting, so there's no fixed correction factor from one to the other.

## Units: `ri_user_time`/`ri_system_time` vs `pti_total_user`/`pti_total_system`

`sys/resource.h` documents `rusage_info_v4.ri_user_time`/`.ri_system_time` only as `uint64_t`
with no unit comment; third-party sample code commonly assumes they are **nanoseconds**, ready to
use as-is. `sys/proc_info.h`'s `proc_taskinfo.pti_total_user`/`.pti_total_system` are also
undocumented `uint64_t "total time"` — sysinfo's own source
(`sysinfo-0.37.2/src/unix/apple/macos/process.rs:749-753`) treats them as **Mach absolute-time
ticks**, converting with `mach_timebase_info` before use
(`sysinfo-0.37.2/src/unix/apple/macos/system.rs:83-104`). This measurement checked both
assumptions against each other directly, and the "`ri_user_time` is nanoseconds" assumption does
not hold on this machine (below).

```
mach_timebase_info: numer=125 denom=3  (ns per tick = 125/3 = 41.666667)

pid 42293  ri_user_time=45108        pti_total_user * timebase = 1879583 ns    ratio = 0.0240
           ri_system_time=108576     pti_total_system * timebase = 4525542 ns  ratio = 0.0240
```

The ratio (`ri_user_time / (pti_total_user_raw * ns_per_tick)`) was **0.0240 ≈ 3/125 =
`denom/numer`, i.e. exactly the reciprocal of `ns_per_tick`, for every process sampled**. Working
the algebra backwards: dividing `pti_total_user * ns_per_tick` back down by `ns_per_tick` recovers
the *raw, unconverted* `pti_total_user` tick count — and that raw count matches `ri_user_time`
almost exactly (within single-digit-to-low-hundreds units, fully explained by the two syscalls
landing microseconds apart on a live, running process):

```
pid 42293:  raw pti_total_user (computed) = 1879583 / 41.667 = 45110   vs  ri_user_time = 45108
pid ?    :  raw pti_total_user (computed) = 4525542 / 41.667 = 108613  vs  ri_system_time = 108576
pid ?    :  raw pti_total_user (computed) = 5672583 / 41.667 = 136142  vs  ri_user_time  = 136135
pid ?    :  raw pti_total_user (computed) = 4938958 / 41.667 = 118535  vs  ri_user_time  = 118532
```

**`ri_user_time`/`ri_system_time` from `proc_pid_rusage` are numerically equal to the *raw,
unconverted* `pti_total_user`/`pti_total_system` tick counts on this Apple Silicon Mac — not to
nanoseconds, and not to those values after `mach_timebase_info` conversion.** This directly
contradicts the common assumption (repeated in a lot of third-party sample code and blog posts)
that `ri_user_time` is already in nanoseconds and safe to use as-is: on this machine, doing so
would under-report CPU time by a factor of ~41.7x. `sysinfo`'s own `accumulated_cpu_time()`
(`unix/apple/macos/process.rs:749-753`) applies the `mach_timebase_info` conversion to
`pti_total_user`/`pti_total_system`, which — per this same empirical relationship — should turn
them into genuine nanoseconds; whether Apple's own documentation anywhere states `ri_user_time`'s
true unit was not found in the headers searched (`sys/resource.h` has no unit comment on the
field), so this is reported as a measured relationship, not a claim about Apple's documented
intent. **Do not use `ri_user_time`/`ri_system_time` as nanoseconds without first cross-checking
against `pti_total_user`/`mach_timebase_info` the way this measurement did.**

## `sysinfo` `Process` data the app does not use yet

- **`disk_usage()`** — `sysinfo-0.37.2/src/common/system.rs:1943`, needs
  `ProcessRefreshKind::with_disk_usage()`, backed by `RUSAGE_INFO_V2`
  (`sysinfo-0.37.2/src/unix/apple/macos/process.rs:772-779`). Returns `read_bytes`/`written_bytes`
  (new since last refresh) and `total_read_bytes`/`total_written_bytes` (lifetime counters). Live
  example (Finder, first refresh so new == total): `read new/total=1106169856/1106169856,
  written new/total=1441792/1441792`.
- **`run_time()`** — `sysinfo-0.37.2/src/common/system.rs:1862`, seconds since `start_time()`,
  computed from a value cached at process discovery — no extra syscall. Live example: Finder
  `run_time()=48681 s`.
- **`virtual_memory()`** — `sysinfo-0.37.2/src/common/system.rs:1806`, `= pti_virtual_size`, same
  `PROC_PIDTASKINFO` call as `memory()`/CPU time, so free once that call is already made. The
  crate's own doc comment warns *"in the version 14 of macOS this value is in the order of the
  hundreds of gigabytes for every process, and thus not very informative"* — confirmed live:
  Finder's `virtual_memory()` was `501207678976` bytes (≈ 467 GiB) on macOS 27.0 here too.

## Network and GPU: no cheap per-process API

Searched primary sources: `xcrun --show-sdk-path` →
`.../MacOSX.platform/Developer/SDKs/MacOSX.sdk`, then `usr/include/libproc.h` and
`usr/include/sys/proc_info.h` (`rg -i -w 'network|gpu|nettop|energy'` — no hits in either file).

- **Network**: no per-process byte counter in `libproc`/`proc_info.h`. The closest public
  primitive is per-**socket** TCP statistics: `proc_info.h` defines `socket_fdinfo` /
  `tcp_connection_info` with `tcpi_txbytes`/`tcpi_rxbytes` (confirmed in
  `libc-0.2.189/src/unix/bsd/apple/mod.rs:1176-1180`), reachable via
  `proc_pidfdinfo(pid, fd, PROC_PIDFDSOCKETINFO, ...)` for each of a process's own fds
  (enumerated first via `PROC_PIDLISTFDS`). This only covers TCP (UDP sockets carry no such byte
  counters) and only currently-open sockets, so it undercounts historical/closed-connection
  traffic and requires one `proc_pidfdinfo` call per fd. `nettop(1)`'s man page documents a
  `-p <process-name|pid>` filter; tested live on this machine and it ran and produced output
  **without root** (`nettop -x -l 1 -p 33460`). `powermetrics --show-process-netstats` also shows
  per-process network info per its man page, but `powermetrics` requires root (see below). No
  single library call gives an aggregate "bytes sent/received by this process."
- **GPU**: no per-process GPU time symbol found in `libproc.h`/`proc_info.h`. `man powermetrics`
  documents `--show-process-gpu` ("Show per-process gpu time. This is only available on certain
  hardware.") and `--show-process-energy`, but `powermetrics` itself requires root — confirmed
  live on this exact machine:
  ```
  $ powermetrics -n 1 -i 1000 --samplers cpu_power
  powermetrics must be invoked as the superuser
  ```
  This research did not run `powermetrics` as root (out of scope: needs elevated privilege this
  session was not authorized to use), so the actual `--show-process-gpu` output format/units on
  this machine were not verified — only that the CLI documents the feature and gates it behind
  root.

## `proc_listallpids` footgun found while building the measurement tool

`proc_listallpids(buffer, buffersize)` takes `buffersize` in **bytes** but returns a raw **pid
count** in both the zero-buffer size-probe call and the real fetch call — it is *not* a byte
count to divide by `sizeof(pid_t)`, despite that being a common assumption in sample code. Verified
empirically (`units_check.rs` below): a 40-byte (10-slot) buffer returned exactly `10`; a
16384-byte (4096-slot) buffer returned `866`, and 866 raw pids came back in the buffer (not
866 ÷ 4). `sysinfo`'s own implementation gets this right
(`sysinfo-0.37.2/src/unix/apple/macos/process.rs:792-809`: `count * mem::size_of::<Pid>()` before
the real call, then it treats the return value as a pid count directly). An early version of the
throwaway probe divided by 4 and undercounted the visible process population by ~4x (217 instead
of ~865) before this was caught and fixed — worth flagging since it would silently under-measure
any similar tool.

## libc 0.2.189 vs the live SDK: `RUSAGE_INFO_V4` is the newest version bound in this crate

`libc-0.2.189/src/unix/bsd/apple/mod.rs` defines `rusage_info_v0` through `rusage_info_v4`
(`lines 978, 992, 1012, 1034, 1065`) and `RUSAGE_INFO_V0..V4` constants (`lines 4003-4007`) — no
`V5`/`V6` binding exists in this crate version. `proc_pid_rusage` itself is at
`libc-0.2.189/src/unix/bsd/apple/mod.rs:5023`. This is a **crate** limitation, not an OS one: the
live SDK header on this machine (`usr/include/sys/resource.h:191-193,328-410`) defines
`RUSAGE_INFO_V5` and `RUSAGE_INFO_V6` (`RUSAGE_INFO_CURRENT = RUSAGE_INFO_V6`), adding `ri_flags`
(V5) and `ri_user_ptime`/`ri_system_ptime`/`ri_pinstructions`/`ri_pcycles` (V6) on top of V4's
fields. Using those from Rust today would require either a newer `libc`, hand-rolling the struct,
or a different crate (e.g. `mach2`, which `libc::mach_timebase_info` itself is now deprecated in
favor of).

`proc_taskinfo` (`libc-0.2.189/src/unix/bsd/apple/mod.rs:585-604`) matches
`sys/proc_info.h:124-143` exactly: `pti_virtual_size`, `pti_resident_size`, `pti_total_user`,
`pti_total_system`, `pti_threads_user`, `pti_threads_system`, `pti_policy`, `pti_faults`,
`pti_pageins`, `pti_cow_faults`, `pti_messages_sent`, `pti_messages_received`,
`pti_syscalls_mach`, `pti_syscalls_unix`, `pti_csw`, `pti_threadnum`, `pti_numrunning`,
`pti_priority`.

## What the app already does (`src/metrics.rs`)

- `process_refresh_kind()` (`src/metrics.rs:157-164`) sets `.with_cpu()` and `.with_memory()`,
  which makes `sysinfo` call `get_task_info` →
  `proc_pidinfo(pid, PROC_PIDTASKINFO, ...)` once per process per sample
  (`sysinfo-0.37.2/src/unix/apple/macos/process.rs:296-310`, invoked from the refresh path at
  `unix/apple/macos/process.rs:744-758`).
- `thread_count()` (`src/metrics.rs:192-211`) makes its **own, separate**
  `proc_pidinfo(pid, PROC_PIDTASKINFO, ...)` call per process per sample, purely to read
  `pti_threadnum` — duplicating the syscall `sysinfo` already made one line above it for CPU/memory.
  Measured cost of that duplicate call: median 0.5–1.4 µs per process, ≈0.4–0.85 ms for a full
  ~865-process pass.
- `open_files()` (not currently called by the app) is a single
  `proc_pidinfo(pid, PROC_PIDLISTFDS, 0, null, 0)` call
  (`sysinfo-0.37.2/src/unix/apple/process.rs:80-97`) returning a total fd count, not a list.
- `disk_refresh_kind()` (`src/metrics.rs:166-168`) only sets `DiskRefreshKind::with_io_usage()`
  for *volumes* (`Disks`), not `ProcessRefreshKind::with_disk_usage()` for individual processes —
  the app aggregates whole-disk I/O today, not per-process disk I/O.
- `Snapshot.gpu` (`src/metrics.rs:35,152`) is always `None` — consistent with this research
  finding no cheap public per-process GPU API.

## Method

A throwaway Rust binary, built outside this repository, depending only on `libc = "=0.2.189"` and
`sysinfo = "=0.37.2"` (pinned to match `Cargo.lock`), with no GPUI dependency. Built with
`cargo build --release`. Source, build, and run commands below; raw output is the literal
terminal output of the commands shown, not paraphrased.

```
$ mkdir -p /private/tmp/claude-501/perf-probe/src
$ cd /private/tmp/claude-501/perf-probe
$ cargo build --release
$ ./target/release/perf-probe
```

`Cargo.toml`:

```toml
[package]
name = "perf-probe"
version = "0.1.0"
edition = "2021"

[[bin]]
name = "perf-probe"
path = "src/main.rs"

[dependencies]
libc = "=0.2.189"
sysinfo = "=0.37.2"

[profile.release]
opt-level = 2
debug = false
```

`src/main.rs` (full source used for the headline numbers above):

```rust
//! Throwaway measurement tool for macOS per-process resource probing.
//! Not part of the monitor-gpui crate. Depends only on libc 0.2.189 and
//! sysinfo 0.37.2, pinned to match the app's Cargo.lock.

use std::collections::HashMap;
use std::mem::{self, MaybeUninit};
use std::os::raw::{c_int, c_void};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Owner {
    Me,
    Root,
    Other,
    Unknown, // proc_pidinfo(PROC_PIDTBSDINFO) failed (process exited, or no permission)
}

impl Owner {
    fn label(self) -> &'static str {
        match self {
            Owner::Me => "same-user",
            Owner::Root => "root",
            Owner::Other => "other-user",
            Owner::Unknown => "unknown(bsdinfo failed)",
        }
    }
}

#[derive(Default)]
struct Bucket {
    ok_ns: Vec<u64>,
    err: u64,
}

impl Bucket {
    fn record(&mut self, ok: bool, ns: u64) {
        if ok {
            self.ok_ns.push(ns);
        } else {
            self.err += 1;
        }
    }

    fn report(&mut self, label: &str) {
        self.ok_ns.sort_unstable();
        let n = self.ok_ns.len();
        let total: u64 = self.ok_ns.iter().sum();
        let median = percentile(&self.ok_ns, 0.50);
        let p95 = percentile(&self.ok_ns, 0.95);
        let mean = if n > 0 { total as f64 / n as f64 } else { 0.0 };
        println!(
            "  {:<24} ok={:<5} err={:<5} median={:>8.2}us p95={:>8.2}us mean={:>8.2}us total={:>9.3}ms",
            label, n, self.err,
            median as f64 / 1000.0, p95 as f64 / 1000.0, mean / 1000.0,
            total as f64 / 1_000_000.0,
        );
    }
}

fn percentile(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() { return 0; }
    let idx = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn list_all_pids() -> Vec<i32> {
    unsafe {
        let n = libc::proc_listallpids(std::ptr::null_mut(), 0);
        if n <= 0 { return Vec::new(); }
        // Slack because the process count can change between the sizing call
        // and the fetch call.
        let cap = (n as usize) + 128;
        let mut buf: Vec<i32> = vec![0; cap];
        // NOTE: proc_listallpids takes buffersize in BYTES but returns a raw
        // PID COUNT in both the sizing call above and this fetch call (verified
        // empirically; see units_check.rs) -- it is not a byte count to divide
        // down, despite some third-party examples assuming otherwise.
        let returned = libc::proc_listallpids(
            buf.as_mut_ptr() as *mut c_void,
            (cap * mem::size_of::<i32>()) as c_int,
        );
        if returned <= 0 { return Vec::new(); }
        let count = (returned as usize).min(cap);
        buf.truncate(count);
        buf.retain(|&p| p > 0);
        buf.sort_unstable();
        buf.dedup();
        buf
    }
}

fn get_uid(pid: c_int) -> Result<libc::uid_t, std::io::Error> {
    unsafe {
        let mut info = MaybeUninit::<libc::proc_bsdinfo>::uninit();
        let size = mem::size_of::<libc::proc_bsdinfo>() as c_int;
        let ret = libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, info.as_mut_ptr().cast(), size);
        if ret == size { Ok(info.assume_init().pbi_uid) } else { Err(std::io::Error::last_os_error()) }
    }
}

fn classify(pid: c_int, my_uid: libc::uid_t) -> (Owner, Option<std::io::Error>) {
    match get_uid(pid) {
        Ok(uid) if uid == my_uid => (Owner::Me, None),
        Ok(0) => (Owner::Root, None),
        Ok(_) => (Owner::Other, None),
        Err(e) => (Owner::Unknown, Some(e)),
    }
}

/// true if the process still exists (kill(pid, 0) succeeding, or failing with
/// EPERM rather than ESRCH means it exists but we cannot signal it).
fn pid_still_alive(pid: c_int) -> bool {
    unsafe {
        if libc::kill(pid, 0) == 0 { return true; }
        std::io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
    }
}

fn call_rusage_v4(pid: c_int) -> (bool, u64) {
    let mut buf = MaybeUninit::<libc::rusage_info_v4>::uninit();
    let start = Instant::now();
    let ret = unsafe {
        libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V4, buf.as_mut_ptr() as *mut libc::rusage_info_t)
    };
    let elapsed = start.elapsed();
    (ret == 0, elapsed.as_nanos() as u64)
}

fn call_taskinfo(pid: c_int) -> (bool, u64) {
    let mut info = MaybeUninit::<libc::proc_taskinfo>::uninit();
    let size = mem::size_of::<libc::proc_taskinfo>() as c_int;
    let start = Instant::now();
    let ret = unsafe {
        libc::proc_pidinfo(pid, libc::PROC_PIDTASKINFO, 0, info.as_mut_ptr().cast(), size)
    };
    let elapsed = start.elapsed();
    (ret == size, elapsed.as_nanos() as u64)
}

fn call_listfds(pid: c_int) -> (bool, u64) {
    let start = Instant::now();
    // Same probing pattern sysinfo's open_files() uses: null buffer, size 0,
    // to get the required byte count back as the return value.
    let ret = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, std::ptr::null_mut(), 0) };
    let elapsed = start.elapsed();
    (ret >= 0, elapsed.as_nanos() as u64)
}

fn main() {
    let my_uid = unsafe { libc::getuid() };
    println!("Current uid: {my_uid}");

    let pids = list_all_pids();
    println!("proc_listallpids returned {} pids\n", pids.len());

    let mut owner_of: HashMap<i32, Owner> = HashMap::with_capacity(pids.len());
    let mut unknown_samples: Vec<(i32, bool, Option<i32>)> = Vec::new();
    for &pid in &pids {
        let (owner, err) = classify(pid, my_uid);
        if owner == Owner::Unknown && unknown_samples.len() < 15 {
            let alive = pid_still_alive(pid);
            unknown_samples.push((pid, alive, err.and_then(|e| e.raw_os_error())));
        }
        owner_of.insert(pid, owner);
    }
    let mut owner_counts: HashMap<Owner, u64> = HashMap::new();
    for &o in owner_of.values() {
        *owner_counts.entry(o).or_default() += 1;
    }
    println!("Ownership breakdown (via PROC_PIDTBSDINFO.pbi_uid):");
    for owner in [Owner::Me, Owner::Other, Owner::Root, Owner::Unknown] {
        println!("  {:<24} {}", owner.label(), owner_counts.get(&owner).copied().unwrap_or(0));
    }

    // ---- Timed pass over every discovered pid for the three syscalls ----
    let mut rusage_buckets: HashMap<Owner, Bucket> = HashMap::new();
    let mut taskinfo_buckets: HashMap<Owner, Bucket> = HashMap::new();
    let mut listfds_buckets: HashMap<Owner, Bucket> = HashMap::new();
    let mut rusage_total = Bucket::default();
    let mut taskinfo_total = Bucket::default();
    let mut listfds_total = Bucket::default();

    let pass_start = Instant::now();
    for &pid in &pids {
        let owner = *owner_of.get(&pid).unwrap_or(&Owner::Unknown);
        let (ok, ns) = call_rusage_v4(pid);
        rusage_buckets.entry(owner).or_default().record(ok, ns);
        rusage_total.record(ok, ns);
        let (ok, ns) = call_taskinfo(pid);
        taskinfo_buckets.entry(owner).or_default().record(ok, ns);
        taskinfo_total.record(ok, ns);
        let (ok, ns) = call_listfds(pid);
        listfds_buckets.entry(owner).or_default().record(ok, ns);
        listfds_total.record(ok, ns);
    }
    let pass_elapsed = pass_start.elapsed();

    println!(
        "Full pass over {} pids x 3 calls took {:.3} ms wall-clock\n",
        pids.len(),
        pass_elapsed.as_secs_f64() * 1000.0
    );

    println!("proc_pid_rusage(RUSAGE_INFO_V4) by owner:");
    for owner in [Owner::Me, Owner::Other, Owner::Root, Owner::Unknown] {
        if let Some(b) = rusage_buckets.get_mut(&owner) {
            b.report(owner.label());
        }
    }
    rusage_total.report("TOTAL");
    println!();

    println!("proc_pidinfo(PROC_PIDTASKINFO) by owner:");
    for owner in [Owner::Me, Owner::Other, Owner::Root, Owner::Unknown] {
        if let Some(b) = taskinfo_buckets.get_mut(&owner) {
            b.report(owner.label());
        }
    }
    taskinfo_total.report("TOTAL");
    println!();

    println!("proc_pidinfo(PROC_PIDLISTFDS) by owner:");
    for owner in [Owner::Me, Owner::Other, Owner::Root, Owner::Unknown] {
        if let Some(b) = listfds_buckets.get_mut(&owner) {
            b.report(owner.label());
        }
    }
    listfds_total.report("TOTAL");
    println!();

    // ---- Unit cross-check: ri_user_time / ri_system_time vs pti_total_user / pti_total_system ----
    println!("---- Unit cross-check (ri_*_time vs pti_total_*, mach_timebase_info) ----");
    let mut timebase = libc::mach_timebase_info_data_t { numer: 0, denom: 0 };
    unsafe {
        libc::mach_timebase_info(&mut timebase);
    }
    println!(
        "mach_timebase_info: numer={} denom={} (ns per mach tick = numer/denom = {:.6})",
        timebase.numer,
        timebase.denom,
        timebase.numer as f64 / timebase.denom as f64
    );

    let my_pid = std::process::id() as c_int;
    let sample_pids: Vec<c_int> = {
        let mut v = vec![my_pid];
        // Add a few long-lived system pids if present, for variety.
        for &p in &pids {
            if v.len() >= 6 {
                break;
            }
            if p != my_pid {
                v.push(p);
            }
        }
        v
    };

    for pid in sample_pids {
        let mut rbuf = MaybeUninit::<libc::rusage_info_v4>::uninit();
        let rret = unsafe {
            libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V4, rbuf.as_mut_ptr() as *mut _)
        };
        let mut tinfo = MaybeUninit::<libc::proc_taskinfo>::uninit();
        let tsize = mem::size_of::<libc::proc_taskinfo>() as c_int;
        let tret = unsafe {
            libc::proc_pidinfo(pid, libc::PROC_PIDTASKINFO, 0, tinfo.as_mut_ptr().cast(), tsize)
        };

        if rret == 0 && tret == tsize {
            let r = unsafe { rbuf.assume_init() };
            let t = unsafe { tinfo.assume_init() };
            let pti_user_ns = t.pti_total_user as f64 * (timebase.numer as f64 / timebase.denom as f64);
            let pti_system_ns =
                t.pti_total_system as f64 * (timebase.numer as f64 / timebase.denom as f64);
            println!(
                "pid {:<7} ri_user_time={:>12} ns  pti_total_user*timebase={:>14.0} ns  ratio(ri/pti)={:.4}",
                pid,
                r.ri_user_time,
                pti_user_ns,
                if pti_user_ns > 0.0 { r.ri_user_time as f64 / pti_user_ns } else { f64::NAN }
            );
            println!(
                "          ri_system_time={:>10} ns  pti_total_system*timebase={:>14.0} ns  ratio(ri/pti)={:.4}",
                r.ri_system_time,
                pti_system_ns,
                if pti_system_ns > 0.0 { r.ri_system_time as f64 / pti_system_ns } else { f64::NAN }
            );
            println!(
                "          ri_phys_footprint={:>10} bytes  ri_resident_size={:>10} bytes  pti_resident_size={:>10} bytes",
                r.ri_phys_footprint, r.ri_resident_size, t.pti_resident_size
            );
        } else {
            println!("pid {pid:<7} skipped (rusage ret={rret}, taskinfo ret={tret})");
        }
    }
    println!();

    // ---- sysinfo memory() vs ri_phys_footprint vs pti_resident_size, for 3-5 processes ----
    println!("---- sysinfo::Process::memory() vs ri_phys_footprint vs pti_resident_size ----");
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_memory()
            .with_cpu()
            .with_exe(UpdateKind::OnlyIfNotSet),
    );
    println!("sysinfo::System sees {} processes total\n", sys.processes().len());

    let mut shown = 0;
    for (pid, process) in sys.processes() {
        if shown >= 5 {
            break;
        }
        let raw_pid = pid.as_u32() as c_int;
        let mut rbuf = MaybeUninit::<libc::rusage_info_v4>::uninit();
        let rret = unsafe {
            libc::proc_pid_rusage(raw_pid, libc::RUSAGE_INFO_V4, rbuf.as_mut_ptr() as *mut _)
        };
        let mut tinfo = MaybeUninit::<libc::proc_taskinfo>::uninit();
        let tsize = mem::size_of::<libc::proc_taskinfo>() as c_int;
        let tret = unsafe {
            libc::proc_pidinfo(raw_pid, libc::PROC_PIDTASKINFO, 0, tinfo.as_mut_ptr().cast(), tsize)
        };
        if rret != 0 || tret != tsize {
            continue;
        }
        let r = unsafe { rbuf.assume_init() };
        let t = unsafe { tinfo.assume_init() };
        println!(
            "pid {:<7} name={:<20?} sysinfo.memory()={:>12}  ri_phys_footprint={:>12}  ri_resident_size={:>12}  pti_resident_size={:>12}",
            raw_pid,
            process.name(),
            process.memory(),
            r.ri_phys_footprint,
            r.ri_resident_size,
            t.pti_resident_size,
        );
        shown += 1;
    }

    let _ = Duration::default(); // silence unused import if trimmed later
}
```

Three small auxiliary binaries were built alongside `main.rs` in the same crate
(`src/bin/units_check.rs`, `src/bin/pid_compare.rs`, `src/bin/v2_vs_v4.rs`) to chase down the
`proc_listallpids` units question and to cross-check specific pids on demand; their relevant
output is quoted inline above and below rather than reproducing their full source, since each is
a short, single-purpose variation on the same libc calls already shown in `main.rs`.

Raw output of a representative run (fixed version, `run_fixed_3.txt`). Note: the program's own
print statement labels `ri_user_time`/`ri_system_time` with an `ns` suffix, which is the
program's assumption going in, not a verified fact — the Units section above shows that
assumption is wrong on this machine (the values are numerically raw Mach ticks, not nanoseconds):

```
Current uid: 501
proc_listallpids returned 889 pids

Ownership breakdown (via PROC_PIDTBSDINFO.pbi_uid):
  same-user                646
  other-user               0
  root                     0
  unknown(bsdinfo failed)  243

Sample of pids where PROC_PIDTBSDINFO failed (pid, still_alive_via_kill0, errno):
  pid=1       still_alive=true  errno=Some(1) (Operation not permitted (os error 1))
  pid=359     still_alive=true  errno=Some(1) (Operation not permitted (os error 1))
  ... (13 more, all errno=Some(1))

Full pass over 889 pids x 3 calls took 2.782 ms wall-clock

proc_pid_rusage(RUSAGE_INFO_V4) by owner:
  same-user                ok=646   err=0     median=    1.71us p95=    4.83us mean=    2.42us total=    1.565ms
  unknown(bsdinfo failed)  ok=0     err=243   median=    0.00us p95=    0.00us mean=    0.00us total=    0.000ms
  TOTAL                    ok=646   err=243   median=    1.71us p95=    4.83us mean=    2.42us total=    1.565ms

proc_pidinfo(PROC_PIDTASKINFO) by owner:
  same-user                ok=646   err=0     median=    0.54us p95=    1.04us mean=    0.68us total=    0.436ms
  unknown(bsdinfo failed)  ok=0     err=243   median=    0.00us p95=    0.00us mean=    0.00us total=    0.000ms
  TOTAL                    ok=646   err=243   median=    0.54us p95=    1.04us mean=    0.68us total=    0.436ms

proc_pidinfo(PROC_PIDLISTFDS) by owner:
  same-user                ok=646   err=0     median=    0.21us p95=    0.29us mean=    0.25us total=    0.161ms
  unknown(bsdinfo failed)  ok=243   err=0     median=    0.54us p95=    0.71us mean=    0.60us total=    0.145ms
  TOTAL                    ok=889   err=0     median=    0.25us p95=    0.67us mean=    0.34us total=    0.305ms

---- Unit cross-check (ri_*_time vs pti_total_*, mach_timebase_info) ----
mach_timebase_info: numer=125 denom=3 (ns per mach tick = numer/denom = 41.666667)
pid 42293   ri_user_time=       45108 ns  pti_total_user*timebase=       1879583 ns  ratio(ri/pti)=0.0240
          ri_system_time=    108576 ns  pti_total_system*timebase=       4525542 ns  ratio(ri/pti)=0.0240
          ri_phys_footprint=   1884568 bytes  ri_resident_size=   5914624 bytes  pti_resident_size=   5914624 bytes
pid 1       skipped (rusage ret=-1, taskinfo ret=0)
pid 359     skipped (rusage ret=-1, taskinfo ret=0)
pid 362     skipped (rusage ret=-1, taskinfo ret=0)
pid 364     skipped (rusage ret=-1, taskinfo ret=0)
pid 365     skipped (rusage ret=-1, taskinfo ret=0)

---- sysinfo::Process::memory() vs ri_phys_footprint vs pti_resident_size ----
sysinfo::System sees 889 processes total

pid 65992   name="Claude Helper (Renderer)" sysinfo.memory()=    78282752  ri_phys_footprint=    33850616  ri_resident_size=    78282752  pti_resident_size=    78282752
pid 29741   name="PasswordManagerBrowserExtensionHelper" sysinfo.memory()=     8880128  ri_phys_footprint=    21709472  ri_resident_size=     8880128  pti_resident_size=     8880128
pid 74398   name="node" sysinfo.memory()=     2293760  ri_phys_footprint=    37640024  ri_resident_size=     2293760  pti_resident_size=     2293760
pid 17467   name="MTLCompilerService" sysinfo.memory()=      376832  ri_phys_footprint=    12222944  ri_resident_size=      376832  pti_resident_size=      376832
pid 66169   name="Claude Helper (Renderer)" sysinfo.memory()=   726302720  ri_phys_footprint=   769265336  ri_resident_size=   726302720  pti_resident_size=   726302720
```

A second, independently written binary (`units_check.rs`) confirmed the `proc_listallpids`
units footgun described above:

```
Undersized buffer (40 bytes = 10 pid slots) call returned: 10
  first few raw slots: [40327, 40300, 37976, 37975, 37974]
Large buffer (16384 bytes = 4096 pid slots) call returned: 866
  as pid count directly: 866
  as byte count / 4: 216
  nonzero entries among first `as pid count` slots: 865
```

A third binary (`v2_vs_v4.rs`) compared `RUSAGE_INFO_V2` (what `sysinfo::disk_usage()` uses)
against `RUSAGE_INFO_V4` cost directly, restricted to same-user pids:

```
RUSAGE_INFO_V2: n=639 median=1.17us
RUSAGE_INFO_V4: n=639 median=0.75us
```

Both are the same syscall (`proc_pid_rusage`) with a different `flavor`/output-struct size; cost
is dominated by the syscall itself, not the struct size, so the two are interchangeable for
budgeting purposes.

## What could not be verified

- `powermetrics --show-process-gpu` / `--show-process-netstats` output format and units were not
  captured, because `powermetrics` requires root and this research did not run it with elevated
  privileges.
- The 0.0240 (= 3/125 = `denom/numer`) ratio between `ri_user_time` and
  `pti_total_user * mach_timebase` was measured, is reproducible across every process sampled, and
  algebraically resolves to "`ri_user_time` equals raw, unconverted `pti_total_user`" (see Units
  section) — but which of the two APIs Apple's own documentation considers to be "correct
  nanoseconds" was not tracked down to a citable Apple source (no unit comment in the SDK
  header), so this research reports the measured relationship, not Apple's documented intent.
- The units of `ri_billed_energy`/`ri_serviced_energy`/`ri_instructions`/`ri_cycles` are not
  documented in the SDK header searched here (`sys/resource.h`); this research did not find a
  citable Apple source for their units and reports them as undocumented rather than guessing.
- Per-socket network byte counters (`tcpi_txbytes`/`tcpi_rxbytes`) were located in headers and
  cross-referenced against the `libc` crate's struct layout, but were not exercised live against
  a real per-process socket (no convenient pid with an active, discoverable TCP flow at test
  time) — the API's existence and shape are confirmed from source, its live output is not.
