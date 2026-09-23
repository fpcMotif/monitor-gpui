# Monitor GPUI

Purpose: learn native Rust GPUI through a small Reaper Monitor-inspired prototype.

1. Inspect the open reference and current GPUI APIs. Done.
2. Build the 1000 × 680 compact dark interface and working controls. Done.
3. Connect read-only macOS metrics through a background collector. Done.
4. Run entry-point checks, inspect native UI flows, and document limitations. Done.

Results and rerun commands are in [VERIFICATION.md](VERIFICATION.md).

Reference: toolbar 38pt, resource strip 82pt, table header 26pt, rows 28pt, footer 30pt.
Four equal resource panels: CPU, Memory, Disk, Network.
Table: process, CPU, CPU history, RAM, RAM history, threads, PID, user.
User narrowed scope: core UI and essential monitoring, not every reference feature.
GPU, power attribution, process tree, menus/settings parity, and Jev integration are deferred.
Performance: virtual rows, bounded 60-sample histories, background collection, event-driven redraws, and pause.
Mise manages pinned tools and project commands. Cargo resolves through the existing mbx wrapper.

Failure modes:
- Native window fails to open or its controls do not change visible state.
- Search, grouping, sorting, or pause produces incorrect visible rows.
- Sampling blocks rendering or reports invented unavailable telemetry.
- History grows without bounds or attributes a reused PID to an older process.
- Empty search results or narrow windows leave controls inaccessible.

Checks: actual binary probe; deterministic fixture UI flows; live native visual inspection.
Jev is optional. Current GPUI Kit and gpui-agent require different GPUI snapshot versions.
