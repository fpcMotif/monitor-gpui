#[path = "../../../../src/metrics.rs"]
pub mod metrics;
pub mod model;

use metrics::{Collector, Process};
use model::{Key, Line, Model, Order, Subject, app_total};
use nsh_core::prelude::*;
use std::{collections::VecDeque, sync::Mutex, time::Instant};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum SortKey {
    Name,
    #[default]
    Cpu,
    Memory,
    Threads,
    Pid,
}

impl From<SortKey> for Key {
    fn from(key: SortKey) -> Self {
        match key {
            SortKey::Name => Key::Name,
            SortKey::Cpu => Key::Cpu,
            SortKey::Memory => Key::Memory,
            SortKey::Threads => Key::Threads,
            SortKey::Pid => Key::Pid,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct View {
    pub query: String,
    pub apps: bool,
    pub sort: SortKey,
    pub descending: bool,
}

impl View {
    fn order(&self) -> Order {
        Order {
            query: self.query.clone(),
            apps: self.apps,
            key: self.sort.into(),
            descending: self.descending,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Row {
    pub key: String,
    pub pid: u32,
    pub name: String,
    pub app: bool,
    pub cpu: Option<f64>,
    pub memory: Option<f64>,
    pub threads: Option<u32>,
    pub count: u32,
    pub user: String,
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Totals {
    pub ready: bool,
    pub cpu: f64,
    pub used_memory: f64,
    pub total_memory: f64,
    pub cores: u32,
    pub uptime: f64,
    pub disk_read: f64,
    pub disk_write: f64,
    pub network_rx: f64,
    pub network_tx: f64,
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Charts {
    pub cpu: Vec<f64>,
    pub memory: Vec<f64>,
    pub disk_read: Vec<f64>,
    pub disk_write: Vec<f64>,
    pub network_rx: Vec<f64>,
    pub network_tx: Vec<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Trend {
    pub cpu: Vec<f64>,
    pub memory: Vec<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Fact {
    pub id: String,
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Member {
    pub pid: u32,
    pub name: String,
    pub cpu: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct Detail {
    pub name: String,
    pub count: Option<u32>,
    pub facts: Vec<Fact>,
    pub trend: Option<Trend>,
    pub members: Vec<Member>,
}

fn series(values: &VecDeque<f32>) -> Vec<f64> {
    values.iter().map(|v| f64::from(*v)).collect()
}

fn dash<T: ToString>(value: Option<T>) -> String {
    value.map_or_else(|| "—".to_owned(), |v| v.to_string())
}

pub fn bytes(value: u64) -> String {
    if value >= 1_000_000_000 {
        format!("{:.2} GB", value as f64 / 1_000_000_000.)
    } else {
        format!("{:.1} MB", value as f64 / 1_000_000.)
    }
}

fn percent(cpu: Option<f32>) -> String {
    cpu.map_or_else(|| "—".to_owned(), |cpu| format!("{cpu:.1}%"))
}

fn row(line: &Line, apps: bool) -> Row {
    let p = &line.process;
    Row {
        key: line.subject(apps).key(),
        pid: p.pid,
        name: p.name.clone(),
        app: p.app.is_some(),
        cpu: p.cpu.map(f64::from),
        memory: p.memory.map(|m| m as f64),
        threads: p.threads,
        count: line.count,
        user: p.user.clone(),
    }
}

fn fact(id: &str, label: &str, value: String) -> Fact {
    Fact {
        id: id.to_owned(),
        label: label.to_owned(),
        value,
    }
}

#[class]
pub struct Dashboard {
    collector: Option<Collector>,
    model: Model,
}

#[class]
impl Dashboard {
    pub fn new() -> Self {
        Dashboard {
            collector: None,
            model: Model::default(),
        }
    }

    pub fn fixture() -> Self {
        let mut model = Model::default();
        for i in 0..60 {
            let mut sample = metrics::fixture();
            sample.cpu *= 0.8 + (i as f32 * 0.71).sin().abs() * 0.2;
            model.accept(sample);
        }
        Dashboard {
            collector: None,
            model,
        }
    }

    pub async fn sample(this: Instance<Self>) -> Result<(), String> {
        let collector = this.with_mut(|d| d.collector.take());
        let (collector, snapshot) = blocking(move || {
            let mut collector = collector.unwrap_or_default();
            let snapshot = collector.sample();
            (collector, snapshot)
        })
        .await
        .map_err(|error| error.to_string())?;
        this.with_mut(|d| {
            d.collector = Some(collector);
            d.model.accept(snapshot);
        });
        Ok(())
    }

    pub fn clear_history(&mut self) {
        self.model.clear_history();
    }

    pub fn rows(&self, view: View) -> Vec<Row> {
        self.model
            .lines(&view.order())
            .iter()
            .map(|line| row(line, view.apps))
            .collect()
    }

    pub fn totals(&self) -> Totals {
        let Some(s) = &self.model.snapshot else {
            return Totals::default();
        };
        Totals {
            ready: s.total_memory > 0,
            cpu: f64::from(s.cpu),
            used_memory: s.used_memory as f64,
            total_memory: s.total_memory as f64,
            cores: s.cores as u32,
            uptime: s.uptime as f64,
            disk_read: s.disk_read_per_sec,
            disk_write: s.disk_write_per_sec,
            network_rx: s.network_rx_per_sec,
            network_tx: s.network_tx_per_sec,
        }
    }

    pub fn charts(&self) -> Charts {
        let m = &self.model;
        Charts {
            cpu: series(&m.cpu),
            memory: series(&m.memory),
            disk_read: series(&m.disk_read),
            disk_write: series(&m.disk_write),
            network_rx: series(&m.network_rx),
            network_tx: series(&m.network_tx),
        }
    }

    pub fn trend(&self, key: String) -> Option<Trend> {
        let history = self.model.history(&Subject::parse(&key)?)?;
        Some(Trend {
            cpu: series(&history.cpu),
            memory: series(&history.memory),
        })
    }

    pub fn detail(&self, key: String, view: View) -> Option<Detail> {
        let subject = Subject::parse(&key)?;
        let order = view.order();
        if !self
            .model
            .shows(&subject, &order, &self.model.lines(&order))
        {
            return None;
        }
        let trend = self.trend(key);
        match subject {
            Subject::Process(pid, start) => {
                let p = self
                    .model
                    .processes()
                    .iter()
                    .find(|p| p.pid == pid && p.start_time == start)?;
                Some(Detail {
                    name: p.name.clone(),
                    count: None,
                    facts: vec![
                        fact("detail-pid", "PID", p.pid.to_string()),
                        fact("detail-parent", "Parent", dash(p.parent)),
                        fact("detail-app", "App", dash(p.app.clone())),
                        fact("detail-user", "User", p.user.clone()),
                        fact("detail-threads", "Threads", dash(p.threads)),
                        fact("detail-cpu", "CPU", percent(p.cpu)),
                        fact(
                            "detail-memory",
                            "Memory",
                            p.memory.map_or("—".into(), bytes),
                        ),
                    ],
                    trend,
                    members: Vec::new(),
                })
            }
            Subject::App(name) => {
                let members: Vec<Process> = self.model.members(&name);
                if members.is_empty() {
                    return None;
                }
                let cpu = members.iter().map(|p| p.cpu).fold(Some(0.), app_total);
                let memory = members.iter().map(|p| p.memory).fold(Some(0), app_total);
                let threads = members.iter().map(|p| p.threads).fold(Some(0), app_total);
                Some(Detail {
                    name,
                    count: Some(members.len() as u32),
                    facts: vec![
                        fact("detail-cpu", "CPU", percent(cpu)),
                        fact("detail-memory", "Memory", memory.map_or("—".into(), bytes)),
                        fact("detail-threads", "Threads", dash(threads)),
                    ],
                    trend,
                    members: members
                        .iter()
                        .map(|p| Member {
                            pid: p.pid,
                            name: p.name.clone(),
                            cpu: p.cpu.map(f64::from),
                        })
                        .collect(),
                })
            }
        }
    }

    pub fn member_key(&self, pid: u32) -> Option<String> {
        self.model
            .processes()
            .iter()
            .find(|p| p.pid == pid)
            .map(|p| Subject::Process(p.pid, p.start_time).key())
    }
}

#[module]
pub struct Launch;

#[module]
impl Launch {
    pub fn fixture() -> bool {
        std::env::args().any(|arg| arg == "--fixture")
    }
}

static STARTED: Mutex<Option<Instant>> = Mutex::new(None);

#[module]
pub struct Bench;

#[module]
impl Bench {
    pub fn sorts() -> Result<Option<u32>, String> {
        let args: Vec<String> = std::env::args().collect();
        let Some(at) = args.iter().position(|arg| arg == "--bench-sort") else {
            return Ok(None);
        };
        match args.get(at + 1).and_then(|count| count.parse::<u32>().ok()) {
            Some(count) if count > 0 => Ok(Some(count)),
            _ => Err("--bench-sort needs a positive count".to_owned()),
        }
    }

    pub fn start() {
        if let Ok(mut started) = STARTED.lock() {
            *started = Some(Instant::now());
        }
    }

    pub async fn mark() -> Result<f64, String> {
        let started = STARTED
            .lock()
            .map_err(|error| error.to_string())?
            .take()
            .ok_or("Bench.mark needs Bench.start first")?;
        let elapsed = run_on_main_thread(move || started.elapsed())
            .await
            .map_err(|error| error.to_string())?;
        let ms = elapsed.as_secs_f64() * 1000.;
        println!("sort_ms={ms:.3}");
        Ok(ms)
    }

    pub fn finish() {
        std::process::exit(0);
    }
}

#[native_module("monitor-native")]
fn native(registry: &mut Registry) {
    registry
        .class::<Dashboard>()
        .module::<Launch>()
        .module::<Bench>();
}
