use std::process::{Command, Stdio};

#[test]
fn probe_reports_live_host_and_its_own_process() {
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

    let snapshot: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("probe must emit one Snapshot JSON value");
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
