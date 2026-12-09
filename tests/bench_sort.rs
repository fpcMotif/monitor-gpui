use std::{
    io::Read,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[test]
fn bench_sort_prints_one_time_per_sort_and_exits() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_monitor-gpui"))
        .args(["--bench-sort", "7"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("start monitor-gpui --bench-sort");
    let deadline = Instant::now() + Duration::from_secs(30);
    let status = loop {
        if let Some(status) = child.try_wait().expect("poll the bench process") {
            break status;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("--bench-sort 7 did not exit within 30 s");
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let mut stdout = String::new();
    child
        .stdout
        .take()
        .expect("piped stdout")
        .read_to_string(&mut stdout)
        .expect("read bench output");
    assert!(status.success(), "bench exited with {status}");
    let times: Vec<f64> = stdout
        .lines()
        .filter_map(|line| line.strip_prefix("sort_ms="))
        .map(|value| value.parse().expect("sort_ms must be a number"))
        .collect();
    assert_eq!(times.len(), 7, "one sort_ms line per sort in {stdout:?}");
    assert!(
        times.iter().all(|ms| *ms > 0.),
        "every sort takes time: {times:?}"
    );
}
