use std::process::{Child, Command, Stdio};

/// Runs the real binary's probe and returns its PID and one Snapshot JSON value.
fn probe() -> (u32, serde_json::Value) {
    let child = Command::new(env!("CARGO_BIN_EXE_monitor-gpui"))
        .arg("--probe")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start monitor-gpui --probe");
    let probe_pid = child.id();
    let output = child.wait_with_output().expect("wait for probe output");
    assert!(
        output.status.success(),
        "probe failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let snapshot =
        serde_json::from_slice(&output.stdout).expect("probe must emit one Snapshot JSON value");
    (probe_pid, snapshot)
}

fn process(snapshot: &serde_json::Value, pid: u32) -> &serde_json::Value {
    snapshot["processes"]
        .as_array()
        .expect("processes must be an array")
        .iter()
        .find(|process| process["pid"].as_u64() == Some(u64::from(pid)))
        .unwrap_or_else(|| panic!("live process list must include PID {pid}"))
}

/// Stops the spinning child even when an assertion fails.
struct Busy(Child);

impl Drop for Busy {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn probe_reports_live_host_and_its_own_process() {
    let (probe_pid, snapshot) = probe();
    let processes = snapshot["processes"]
        .as_array()
        .expect("processes must be an array");
    assert!(!processes.is_empty(), "live process list must not be empty");
    assert!(
        processes
            .iter()
            .any(|process| process["pid"].as_u64() == Some(u64::from(probe_pid))),
        "probe must include its own live PID {probe_pid}"
    );

    let cpu = snapshot["cpu"].as_f64().expect("host CPU must be numeric");
    assert!(
        (0.0..=100.0).contains(&cpu),
        "host CPU must be 0..=100, got {cpu}"
    );
    let total = snapshot["total_memory"]
        .as_u64()
        .expect("total memory must be a byte count");
    let used = snapshot["used_memory"]
        .as_u64()
        .expect("used memory must be a byte count");
    assert!(total > 0, "total memory must be positive");
    assert!(used <= total, "used memory {used} exceeds total {total}");
    assert!(
        snapshot["cores"].as_u64().is_some_and(|cores| cores > 0),
        "core count must be positive"
    );
}

#[test]
fn probe_reports_unknown_for_a_process_it_cannot_read() {
    let (probe_pid, snapshot) = probe();
    // launchd belongs to root. Without root, macOS refuses its task info.
    let launchd = process(&snapshot, 1);
    let root = unsafe { libc::geteuid() } == 0;
    for field in ["cpu", "memory", "threads"] {
        assert_eq!(
            launchd[field].is_null(),
            !root,
            "launchd {field} is {} while running as root: {root}",
            launchd[field]
        );
    }

    let own = process(&snapshot, probe_pid);
    assert!(
        own["cpu"].as_f64().is_some(),
        "an idle readable process has a measured CPU value, got {}",
        own["cpu"]
    );
    assert!(
        own["memory"].as_u64().is_some_and(|bytes| bytes > 0),
        "the probe's own memory must be readable, got {}",
        own["memory"]
    );
    assert!(
        own["threads"].as_u64().is_some_and(|threads| threads > 0),
        "the probe's own thread count must be readable, got {}",
        own["threads"]
    );
}

#[test]
fn probe_measures_a_spinning_process_at_about_one_core() {
    let busy = Busy(
        Command::new("/usr/bin/yes")
            .stdout(Stdio::null())
            .spawn()
            .expect("start yes"),
    );
    let (_, snapshot) = probe();
    let cpu = process(&snapshot, busy.0.id())["cpu"]
        .as_f64()
        .expect("a child of this user must have a readable CPU value");
    // Percent of one core. A unit slip between Mach ticks and nanoseconds is off by about 40x.
    assert!(
        (20.0..=150.0).contains(&cpu),
        "a single spinning thread must read near 100%, got {cpu}%"
    );
}
