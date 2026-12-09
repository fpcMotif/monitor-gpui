use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use crate::metrics::{Process, Snapshot};

pub const SLOTS: usize = 60;
pub const INTERVALS: [f32; 4] = [0.5, 1.0, 2.0, 5.0];

#[derive(Default)]
pub struct History {
    pub cpu: VecDeque<f32>,
    pub memory: VecDeque<f32>,
}

impl History {
    fn push(&mut self, cpu: Option<f32>, memory: Option<u64>) {
        if let Some(cpu) = cpu {
            push(&mut self.cpu, cpu);
        }
        if let Some(memory) = memory {
            push(&mut self.memory, memory as f32);
        }
    }
}

fn push(history: &mut VecDeque<f32>, value: f32) {
    if history.len() == SLOTS {
        history.pop_front();
    }
    history.push_back(value);
}

#[derive(Default)]
pub struct Trends {
    pub cpu: VecDeque<f32>,
    pub memory: VecDeque<f32>,
    pub disk_read: VecDeque<f32>,
    pub disk_write: VecDeque<f32>,
    pub network_rx: VecDeque<f32>,
    pub network_tx: VecDeque<f32>,
    pub processes: HashMap<(u32, u64), History>,
    pub apps: HashMap<String, History>,
}

impl Trends {
    pub fn accept(&mut self, sample: &Snapshot) {
        push(&mut self.cpu, sample.cpu);
        push(&mut self.memory, sample.used_memory as f32);
        push(&mut self.disk_read, sample.disk_read_per_sec as f32);
        push(&mut self.disk_write, sample.disk_write_per_sec as f32);
        push(&mut self.network_rx, sample.network_rx_per_sec as f32);
        push(&mut self.network_tx, sample.network_tx_per_sec as f32);
        let identities: HashSet<_> = sample
            .processes
            .iter()
            .map(|p| (p.pid, p.start_time))
            .collect();
        self.processes.retain(|key, _| identities.contains(key));
        let mut apps: HashMap<&str, (Option<f32>, Option<u64>)> = HashMap::new();
        for p in &sample.processes {
            self.processes
                .entry((p.pid, p.start_time))
                .or_default()
                .push(p.cpu, p.memory);
            if let Some(app) = &p.app {
                let (cpu, memory) = apps.entry(app).or_insert((Some(0.0), Some(0)));
                *cpu = app_total(*cpu, p.cpu);
                *memory = app_total(*memory, p.memory);
            }
        }
        self.apps.retain(|key, _| apps.contains_key(key.as_str()));
        for (name, (cpu, memory)) in apps {
            self.apps
                .entry(name.to_owned())
                .or_default()
                .push(cpu, memory);
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub process: Process,
    pub count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Name,
    Cpu,
    Memory,
    Threads,
    Pid,
}

impl Sort {
    pub const ALL: [Sort; 5] = [
        Sort::Name,
        Sort::Cpu,
        Sort::Memory,
        Sort::Threads,
        Sort::Pid,
    ];

    fn unknown(self, p: &Process) -> bool {
        match self {
            Sort::Cpu => p.cpu.is_none(),
            Sort::Memory => p.memory.is_none(),
            Sort::Threads => p.threads.is_none(),
            Sort::Name | Sort::Pid => false,
        }
    }

    fn compare(self, a: &Process, b: &Process) -> Ordering {
        match self {
            Sort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            Sort::Cpu => a
                .cpu
                .zip(b.cpu)
                .map_or(Ordering::Equal, |(a, b)| a.total_cmp(&b)),
            Sort::Memory => a.memory.cmp(&b.memory),
            Sort::Threads => a.threads.cmp(&b.threads),
            Sort::Pid => a.pid.cmp(&b.pid),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub cpu: bool,
    pub memory: bool,
    pub disk: bool,
    pub network: bool,
    pub cpu_column: bool,
    pub memory_column: bool,
    pub threads: bool,
    pub pid: bool,
    pub user: bool,
}

impl Layout {
    pub const ALL: Layout = Layout {
        cpu: true,
        memory: true,
        disk: true,
        network: true,
        cpu_column: true,
        memory_column: true,
        threads: true,
        pid: true,
        user: true,
    };
    pub const MEMORY: Layout = Layout {
        cpu: false,
        memory: true,
        disk: false,
        network: false,
        cpu_column: false,
        memory_column: true,
        threads: false,
        pid: false,
        user: false,
    };
    pub const PROCESSES: Layout = Layout {
        cpu: false,
        memory: false,
        disk: false,
        network: false,
        cpu_column: true,
        memory_column: true,
        threads: false,
        pid: true,
        user: true,
    };
    pub const PRESETS: [(&'static str, &'static str, Layout); 3] = [
        ("view-all", "All", Layout::ALL),
        ("view-memory", "Memory", Layout::MEMORY),
        ("view-processes", "Processes", Layout::PROCESSES),
    ];

    pub fn any_panel(&self) -> bool {
        self.cpu || self.memory || self.disk || self.network
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Detail {
    Process { pid: u32, start: u64 },
    App { name: String },
}

impl Detail {
    pub fn of(row: &Row, apps: bool) -> Detail {
        if apps {
            Detail::App {
                name: row.process.name.clone(),
            }
        } else {
            Detail::Process {
                pid: row.process.pid,
                start: row.process.start_time,
            }
        }
    }
}

pub fn rows(
    processes: &[Process],
    apps: bool,
    query: &str,
    sort: Sort,
    descending: bool,
) -> Vec<Row> {
    let query = query.to_lowercase();
    let mut rows: Vec<Row> = if apps {
        let mut groups: BTreeMap<&str, Row> = BTreeMap::new();
        for p in processes {
            let Some(name) = &p.app else { continue };
            if let Some(row) = groups.get_mut(name.as_str()) {
                row.process.cpu = app_total(row.process.cpu, p.cpu);
                row.process.memory = app_total(row.process.memory, p.memory);
                row.process.threads = app_total(row.process.threads, p.threads);
                row.process.pid = row.process.pid.min(p.pid);
                row.count += 1;
            } else {
                let mut process = p.clone();
                process.name = name.clone();
                groups.insert(name, Row { process, count: 1 });
            }
        }
        groups.into_values().collect()
    } else {
        processes
            .iter()
            .map(|p| Row {
                process: p.clone(),
                count: 1,
            })
            .collect()
    };
    rows.retain(|r| {
        query.is_empty()
            || r.process.name.to_lowercase().contains(&query)
            || r.process.pid.to_string().contains(&query)
            || r.process.user.to_lowercase().contains(&query)
    });
    rows.sort_by(|a, b| {
        let order = sort.compare(&a.process, &b.process);
        sort.unknown(&a.process)
            .cmp(&sort.unknown(&b.process))
            .then(if descending { order.reverse() } else { order })
            .then(a.process.pid.cmp(&b.process.pid))
    });
    rows
}

pub fn app_total<T: std::ops::Add<Output = T>>(total: Option<T>, value: Option<T>) -> Option<T> {
    total.zip(value).map(|(total, value)| total + value)
}

pub fn bytes(value: u64) -> String {
    if value >= 1_000_000_000 {
        format!("{:.2} GB", value as f64 / 1_000_000_000.0)
    } else {
        format!("{:.1} MB", value as f64 / 1_000_000.0)
    }
}

pub fn rate(value: f64) -> String {
    if value >= 1_000_000.0 {
        format!("{:.1} MB/s", value / 1_000_000.0)
    } else {
        format!("{:.0} KB/s", value / 1_000.0)
    }
}

pub fn ceiling(values: &VecDeque<f32>) -> f32 {
    values.iter().copied().fold(1.0, f32::max) * 1.1
}
