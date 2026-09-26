use std::path::{Component, Path};
use std::time::Instant;

use serde::Serialize;
use sysinfo::{
    CpuRefreshKind, DiskRefreshKind, Disks, Networks, ProcessRefreshKind, ProcessesToUpdate,
    System, UpdateKind, Users,
};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Process {
    pub pid: u32,
    pub parent: Option<u32>,
    pub start_time: u64,
    pub name: String,
    pub app: Option<String>,
    pub cpu: f32,
    pub memory: u64,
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
        system.refresh_processes_specifics(ProcessesToUpdate::All, true, process_refresh_kind());

        let networks = Networks::new_with_refreshed_list();
        let disks = Disks::new_with_refreshed_list_specifics(disk_refresh_kind());
        let users = Users::new_with_refreshed_list();

        Self {
            system,
            networks,
            disks,
            users,
            last_sample: Instant::now(),
        }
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

                Process {
                    pid: pid.as_u32(),
                    parent: process.parent().map(|parent| parent.as_u32()),
                    start_time: process.start_time(),
                    name: process.name().to_string_lossy().into_owned(),
                    app: process.exe().and_then(app_name),
                    cpu: process.cpu_usage(),
                    memory: process.memory(),
                    threads: thread_count(pid.as_u32()),
                    user,
                }
            })
            .collect();
        processes.sort_by(|left, right| right.cpu.total_cmp(&left.cpu));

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
    ProcessRefreshKind::nothing()
        .with_cpu()
        .with_memory()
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

#[cfg(target_os = "macos")]
fn thread_count(pid: u32) -> Option<u32> {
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
    u32::try_from(info.pti_threadnum).ok()
}

#[cfg(not(target_os = "macos"))]
fn thread_count(_pid: u32) -> Option<u32> {
    None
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
                cpu: 35.0,
                memory: 500_000_000,
                threads: Some(12),
                user: "demo".to_owned(),
            },
            Process {
                pid: 102,
                parent: Some(101),
                start_time: 1_001,
                name: "Atlas Helper".to_owned(),
                app: Some("Atlas".to_owned()),
                cpu: 15.0,
                memory: 100_000_000,
                threads: Some(6),
                user: "demo".to_owned(),
            },
            Process {
                pid: 201,
                parent: None,
                start_time: 2_000,
                name: "Terminal".to_owned(),
                app: Some("Terminal".to_owned()),
                cpu: 5.0,
                memory: 50_000_000,
                threads: Some(4),
                user: "demo".to_owned(),
            },
            Process {
                pid: 1,
                parent: None,
                start_time: 1,
                name: "kernel_task".to_owned(),
                app: None,
                cpu: 3.0,
                memory: 200_000_000,
                threads: Some(2),
                user: "root".to_owned(),
            },
        ],
        gpu: None,
    }
}
