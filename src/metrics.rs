use std::collections::HashMap;
use std::path::{Component, Path};
use std::time::Instant;

use serde::Serialize;
use sysinfo::{
    CpuRefreshKind, DiskRefreshKind, Disks, MINIMUM_CPU_UPDATE_INTERVAL, Networks,
    ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind, Users,
};

/// CPU, memory, and threads are `None`, not zero, when macOS refuses to report them.
/// Without root it refuses them for processes owned by root or other users.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Process {
    pub pid: u32,
    pub parent: Option<u32>,
    pub start_time: u64,
    pub name: String,
    pub app: Option<String>,
    pub cpu: Option<f32>,
    pub memory: Option<u64>,
    pub threads: Option<u32>,
    pub user: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Snapshot {
    pub cpu: f32,
    pub used_memory: u64,
    pub total_memory: u64,
    pub disk_read_per_sec: f64,
    pub disk_write_per_sec: f64,
    pub network_rx_per_sec: f64,
    pub network_tx_per_sec: f64,
    pub uptime: u64,
    pub cores: usize,
    pub processes: Vec<Process>,
    pub gpu: Option<f32>,
}

pub struct Collector {
    system: System,
    networks: Networks,
    disks: Disks,
    users: Users,
    last_sample: Instant,
    /// Lifetime CPU time of each readable process at the last sample, in Mach ticks.
    cpu_ticks: HashMap<(u32, u64), u64>,
    nanos_per_tick: f64,
}

impl Default for Collector {
    fn default() -> Self {
        Self::new()
    }
}

impl Collector {
    pub fn new() -> Self {
        let mut system = System::new();
        system.refresh_cpu_list(CpuRefreshKind::everything());
        system.refresh_memory();

        let networks = Networks::new_with_refreshed_list();
        let disks = Disks::new_with_refreshed_list_specifics(disk_refresh_kind());
        let users = Users::new_with_refreshed_list();

        let mut collector = Self {
            system,
            networks,
            disks,
            users,
            last_sample: Instant::now(),
            cpu_ticks: HashMap::new(),
            nanos_per_tick: nanos_per_tick(),
        };
        // CPU use is the change between two readings of CPU time. This takes the first.
        collector.sample();
        collector
    }

    pub fn sample(&mut self) -> Snapshot {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            process_refresh_kind(),
        );
        self.networks.refresh(true);
        self.disks.refresh_specifics(true, disk_refresh_kind());

        let now = Instant::now();
        let elapsed = now.duration_since(self.last_sample).as_secs_f64();
        self.last_sample = now;

        // These are sysinfo volume counters; shared APFS devices can make their sum an estimate.
        let disk_read = self
            .disks
            .list()
            .iter()
            .map(|disk| disk.usage().read_bytes)
            .sum::<u64>();
        let disk_write = self
            .disks
            .list()
            .iter()
            .map(|disk| disk.usage().written_bytes)
            .sum::<u64>();
        let network_rx = self
            .networks
            .values()
            .map(|network| network.received())
            .sum::<u64>();
        let network_tx = self
            .networks
            .values()
            .map(|network| network.transmitted())
            .sum::<u64>();

        // Like sysinfo, count a shorter interval as the minimum, so a quick reading cannot spike.
        let cpu_seconds = elapsed.max(MINIMUM_CPU_UPDATE_INTERVAL.as_secs_f64());
        let mut cpu_ticks = HashMap::with_capacity(self.cpu_ticks.len());
        let mut processes: Vec<Process> = self
            .system
            .processes()
            .iter()
            .map(|(pid, process)| {
                let user = process
                    .user_id()
                    .map(|uid| {
                        self.users
                            .get_user_by_id(uid)
                            .map(|user| user.name().to_owned())
                            .unwrap_or_else(|| format!("{}", **uid))
                    })
                    .unwrap_or_else(|| "Unknown".to_owned());
                let identity = (pid.as_u32(), process.start_time());
                let task = task_info(pid.as_u32());
                let cpu = task.map(|task| {
                    cpu_ticks.insert(identity, task.cpu_ticks);
                    // A new process has no earlier reading. sysinfo also reports 0 for it.
                    self.cpu_ticks.get(&identity).map_or(0., |before| {
                        let busy = task.cpu_ticks.saturating_sub(*before) as f64
                            * self.nanos_per_tick
                            / 1e9;
                        (busy / cpu_seconds * 100.) as f32
                    })
                });

                Process {
                    pid: pid.as_u32(),
                    parent: process.parent().map(|parent| parent.as_u32()),
                    start_time: process.start_time(),
                    name: process.name().to_string_lossy().into_owned(),
                    app: process.exe().and_then(app_name),
                    cpu,
                    memory: task.map(|task| task.memory),
                    threads: task.and_then(|task| task.threads),
                    user,
                }
            })
            .collect();
        self.cpu_ticks = cpu_ticks;
        // Busiest first. Processes macOS would not report on come last.
        processes.sort_by(|left, right| match (right.cpu, left.cpu) {
            (Some(right), Some(left)) => right.total_cmp(&left),
            (right, left) => right.is_some().cmp(&left.is_some()),
        });

        Snapshot {
            cpu: self.system.global_cpu_usage().clamp(0.0, 100.0),
            used_memory: self.system.used_memory(),
            total_memory: self.system.total_memory(),
            disk_read_per_sec: per_second(disk_read, elapsed),
            disk_write_per_sec: per_second(disk_write, elapsed),
            network_rx_per_sec: per_second(network_rx, elapsed),
            network_tx_per_sec: per_second(network_tx, elapsed),
            uptime: System::uptime(),
            cores: self.system.cpus().len(),
            processes,
            gpu: None,
        }
    }
}

fn process_refresh_kind() -> ProcessRefreshKind {
    // CPU and memory come from `task_info`, which reports a refused read as unknown.
    // sysinfo reports zeros instead, and would repeat the same system call.
    ProcessRefreshKind::nothing()
        .with_exe(UpdateKind::OnlyIfNotSet)
        .with_user(UpdateKind::OnlyIfNotSet)
        .without_tasks()
}

fn disk_refresh_kind() -> DiskRefreshKind {
    DiskRefreshKind::nothing().with_io_usage()
}

fn per_second(bytes: u64, elapsed: f64) -> f64 {
    if elapsed < 0.1 {
        0.0
    } else {
        bytes as f64 / elapsed
    }
}

fn app_name(executable: &Path) -> Option<String> {
    executable
        .components()
        .find_map(|component| match component {
            Component::Normal(name) => name
                .to_str()
                .and_then(|name| name.strip_suffix(".app"))
                .filter(|name| !name.is_empty())
                .map(str::to_owned),
            _ => None,
        })
}

/// What one `PROC_PIDTASKINFO` read reports about a process.
#[derive(Clone, Copy)]
struct TaskInfo {
    /// Lifetime user and system CPU time, in Mach ticks.
    cpu_ticks: u64,
    /// Resident memory in bytes, the figure sysinfo's `Process::memory()` reports.
    memory: u64,
    threads: Option<u32>,
}

/// Without root, macOS refuses this read for processes owned by root or other users.
#[cfg(target_os = "macos")]
fn task_info(pid: u32) -> Option<TaskInfo> {
    let pid = libc::c_int::try_from(pid).ok()?;
    let size = libc::c_int::try_from(std::mem::size_of::<libc::proc_taskinfo>()).ok()?;
    let mut info = std::mem::MaybeUninit::<libc::proc_taskinfo>::uninit();
    // libproc writes this fixed-size structure only when the call returns its full size.
    let bytes = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTASKINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        )
    };
    if bytes != size {
        return None;
    }
    let info = unsafe { info.assume_init() };
    Some(TaskInfo {
        cpu_ticks: info.pti_total_user.saturating_add(info.pti_total_system),
        memory: info.pti_resident_size,
        threads: u32::try_from(info.pti_threadnum).ok(),
    })
}

#[cfg(not(target_os = "macos"))]
fn task_info(_pid: u32) -> Option<TaskInfo> {
    None
}

/// Mach ticks are not nanoseconds on Apple silicon.
#[cfg(target_os = "macos")]
#[allow(deprecated)] // libc defers to the mach2 crate; one call does not justify that dependency.
fn nanos_per_tick() -> f64 {
    let mut timebase = libc::mach_timebase_info { numer: 0, denom: 0 };
    let status = unsafe { libc::mach_timebase_info(&mut timebase) };
    if status != libc::KERN_SUCCESS || timebase.denom == 0 {
        return 1.;
    }
    f64::from(timebase.numer) / f64::from(timebase.denom)
}

#[cfg(not(target_os = "macos"))]
fn nanos_per_tick() -> f64 {
    1.
}

pub fn fixture() -> Snapshot {
    Snapshot {
        cpu: 58.0,
        used_memory: 12_000_000_000,
        total_memory: 32_000_000_000,
        disk_read_per_sec: 1_500_000.0,
        disk_write_per_sec: 500_000.0,
        network_rx_per_sec: 100_000.0,
        network_tx_per_sec: 50_000.0,
        uptime: 86_400,
        cores: 12,
        processes: vec![
            Process {
                pid: 101,
                parent: None,
                start_time: 1_000,
                name: "Atlas".to_owned(),
                app: Some("Atlas".to_owned()),
                cpu: Some(35.0),
                memory: Some(500_000_000),
                threads: Some(12),
                user: "demo".to_owned(),
            },
            Process {
                pid: 102,
                parent: Some(101),
                start_time: 1_001,
                name: "Atlas Helper".to_owned(),
                app: Some("Atlas".to_owned()),
                cpu: Some(15.0),
                memory: Some(100_000_000),
                threads: Some(6),
                user: "demo".to_owned(),
            },
            Process {
                pid: 201,
                parent: None,
                start_time: 2_000,
                name: "Terminal".to_owned(),
                app: Some("Terminal".to_owned()),
                cpu: Some(5.0),
                memory: Some(50_000_000),
                threads: Some(4),
                user: "demo".to_owned(),
            },
            Process {
                pid: 1,
                parent: None,
                start_time: 1,
                name: "kernel_task".to_owned(),
                app: None,
                cpu: Some(3.0),
                memory: Some(200_000_000),
                threads: Some(2),
                user: "root".to_owned(),
            },
            Process {
                pid: 301,
                parent: None,
                start_time: 3_000,
                name: "Vault".to_owned(),
                app: Some("Vault".to_owned()),
                cpu: Some(2.0),
                memory: Some(80_000_000),
                threads: Some(5),
                user: "demo".to_owned(),
            },
            // Owned by root, so macOS refuses to report its resources without root.
            Process {
                pid: 302,
                parent: None,
                start_time: 3_001,
                name: "Vault Helper".to_owned(),
                app: Some("Vault".to_owned()),
                cpu: None,
                memory: None,
                threads: None,
                user: "root".to_owned(),
            },
            // Readable and idle: a measured zero.
            Process {
                pid: 401,
                parent: None,
                start_time: 4_000,
                name: "mdworker".to_owned(),
                app: None,
                cpu: Some(0.0),
                memory: Some(20_000_000),
                threads: Some(3),
                user: "demo".to_owned(),
            },
            Process {
                pid: 402,
                parent: None,
                start_time: 4_001,
                name: "coreaudiod".to_owned(),
                app: None,
                cpu: None,
                memory: None,
                threads: None,
                user: "_coreaudiod".to_owned(),
            },
        ],
        gpu: None,
    }
}
