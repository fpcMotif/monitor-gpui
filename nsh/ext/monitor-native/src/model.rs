use crate::metrics::{Process, Snapshot};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
};

const SPAN: usize = 60;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Key {
    Name,
    #[default]
    Cpu,
    Memory,
    Threads,
    Pid,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Order {
    pub query: String,
    pub apps: bool,
    pub key: Key,
    pub descending: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub process: Process,
    pub count: u32,
}

impl Line {
    pub fn subject(&self, apps: bool) -> Subject {
        if apps {
            Subject::App(self.process.name.clone())
        } else {
            Subject::Process(self.process.pid, self.process.start_time)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Subject {
    Process(u32, u64),
    App(String),
}

impl Subject {
    pub fn parse(key: &str) -> Option<Self> {
        if let Some(name) = key.strip_prefix("app:") {
            return Some(Subject::App(name.to_owned()));
        }
        let (pid, start) = key.strip_prefix("pid:")?.split_once(':')?;
        Some(Subject::Process(pid.parse().ok()?, start.parse().ok()?))
    }

    pub fn key(&self) -> String {
        match self {
            Subject::Process(pid, start) => format!("pid:{pid}:{start}"),
            Subject::App(name) => format!("app:{name}"),
        }
    }
}

#[derive(Clone, Debug, Default)]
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
    if history.len() == SPAN {
        history.pop_front();
    }
    history.push_back(value);
}

#[derive(Default)]
pub struct Model {
    pub snapshot: Option<Snapshot>,
    pub processes: HashMap<(u32, u64), History>,
    pub apps: HashMap<String, History>,
    pub cpu: VecDeque<f32>,
    pub memory: VecDeque<f32>,
    pub disk_read: VecDeque<f32>,
    pub disk_write: VecDeque<f32>,
    pub network_rx: VecDeque<f32>,
    pub network_tx: VecDeque<f32>,
}

pub fn app_total<T: std::ops::Add<Output = T>>(total: Option<T>, value: Option<T>) -> Option<T> {
    total.zip(value).map(|(total, value)| total + value)
}

impl Model {
    pub fn accept(&mut self, sample: Snapshot) {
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
        let mut apps: HashMap<String, (Option<f32>, Option<u64>)> = HashMap::new();
        for p in &sample.processes {
            self.processes
                .entry((p.pid, p.start_time))
                .or_default()
                .push(p.cpu, p.memory);
            if let Some(app) = &p.app {
                let (cpu, memory) = apps.entry(app.clone()).or_insert((Some(0.), Some(0)));
                *cpu = app_total(*cpu, p.cpu);
                *memory = app_total(*memory, p.memory);
            }
        }
        self.apps.retain(|key, _| apps.contains_key(key));
        for (name, (cpu, memory)) in apps {
            self.apps.entry(name).or_default().push(cpu, memory);
        }
        self.snapshot = Some(sample);
    }

    pub fn clear_history(&mut self) {
        for series in [
            &mut self.cpu,
            &mut self.memory,
            &mut self.disk_read,
            &mut self.disk_write,
            &mut self.network_rx,
            &mut self.network_tx,
        ] {
            series.clear();
        }
        self.processes.clear();
        self.apps.clear();
    }

    pub fn processes(&self) -> &[Process] {
        self.snapshot
            .as_ref()
            .map_or(&[], |s| s.processes.as_slice())
    }

    pub fn lines(&self, order: &Order) -> Vec<Line> {
        let query = order.query.to_lowercase();
        let mut lines: Vec<Line> = if order.apps {
            let mut groups: BTreeMap<String, Line> = BTreeMap::new();
            for p in self.processes() {
                let Some(name) = &p.app else {
                    continue;
                };
                if let Some(line) = groups.get_mut(name) {
                    line.process.cpu = app_total(line.process.cpu, p.cpu);
                    line.process.memory = app_total(line.process.memory, p.memory);
                    line.process.threads = app_total(line.process.threads, p.threads);
                    line.process.pid = line.process.pid.min(p.pid);
                    line.count += 1;
                } else {
                    let mut process = p.clone();
                    process.name = name.clone();
                    groups.insert(name.clone(), Line { process, count: 1 });
                }
            }
            groups.into_values().collect()
        } else {
            self.processes()
                .iter()
                .map(|p| Line {
                    process: p.clone(),
                    count: 1,
                })
                .collect()
        };
        lines.retain(|l| {
            query.is_empty()
                || l.process.name.to_lowercase().contains(&query)
                || l.process.pid.to_string().contains(&query)
                || l.process.user.to_lowercase().contains(&query)
        });
        let unknown = |p: &Process| match order.key {
            Key::Cpu => p.cpu.is_none(),
            Key::Memory => p.memory.is_none(),
            Key::Threads => p.threads.is_none(),
            Key::Name | Key::Pid => false,
        };
        lines.sort_by(|a, b| {
            let cmp = match order.key {
                Key::Name => a
                    .process
                    .name
                    .to_lowercase()
                    .cmp(&b.process.name.to_lowercase()),
                Key::Cpu => a
                    .process
                    .cpu
                    .zip(b.process.cpu)
                    .map_or(Ordering::Equal, |(a, b)| a.total_cmp(&b)),
                Key::Memory => a.process.memory.cmp(&b.process.memory),
                Key::Threads => a.process.threads.cmp(&b.process.threads),
                Key::Pid => a.process.pid.cmp(&b.process.pid),
            };
            unknown(&a.process)
                .cmp(&unknown(&b.process))
                .then(if order.descending { cmp.reverse() } else { cmp })
                .then(a.process.pid.cmp(&b.process.pid))
        });
        lines
    }

    pub fn history(&self, subject: &Subject) -> Option<&History> {
        match subject {
            Subject::Process(pid, start) => self.processes.get(&(*pid, *start)),
            Subject::App(name) => self.apps.get(name),
        }
    }

    pub fn shows(&self, subject: &Subject, order: &Order, lines: &[Line]) -> bool {
        match subject {
            Subject::Process(pid, start) => {
                let alive = self
                    .processes()
                    .iter()
                    .any(|p| p.pid == *pid && p.start_time == *start);
                alive
                    && (order.apps
                        || lines
                            .iter()
                            .any(|l| l.process.pid == *pid && l.process.start_time == *start))
            }
            Subject::App(name) => order.apps && lines.iter().any(|l| &l.process.name == name),
        }
    }

    pub fn members(&self, name: &str) -> Vec<Process> {
        self.processes()
            .iter()
            .filter(|p| p.app.as_deref() == Some(name))
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::fixture;

    fn model() -> Model {
        let mut model = Model::default();
        model.accept(fixture());
        model
    }

    fn pids(lines: &[Line]) -> Vec<u32> {
        lines.iter().map(|l| l.process.pid).collect()
    }

    fn order(key: Key, descending: bool) -> Order {
        Order {
            key,
            descending,
            ..Order::default()
        }
    }

    #[test]
    fn unknown_values_sort_last_in_both_directions() {
        let model = model();
        for key in [Key::Cpu, Key::Memory, Key::Threads] {
            for descending in [true, false] {
                let lines = model.lines(&order(key, descending));
                let unknown_from = lines
                    .iter()
                    .position(|l| l.process.cpu.is_none())
                    .expect("the fixture has unreadable rows");
                assert!(
                    lines[unknown_from..]
                        .iter()
                        .all(|l| l.process.cpu.is_none()),
                    "{key:?} descending={descending}: {:?}",
                    pids(&lines)
                );
            }
        }
    }

    #[test]
    fn cpu_sort_reverses_known_rows() {
        let model = model();
        let down = model.lines(&order(Key::Cpu, true));
        let up = model.lines(&order(Key::Cpu, false));
        let known = |lines: &[Line]| {
            lines
                .iter()
                .filter(|l| l.process.cpu.is_some())
                .map(|l| l.process.pid)
                .collect::<Vec<_>>()
        };
        let mut reversed = known(&up);
        reversed.reverse();
        assert_eq!(known(&down), reversed);
        assert!(
            down.iter().position(|l| l.process.pid == 101)
                < down.iter().position(|l| l.process.pid == 201)
        );
    }

    #[test]
    fn apps_group_members_and_one_unknown_member_makes_the_total_unknown() {
        let model = model();
        let lines = model.lines(&Order {
            apps: true,
            ..Order::default()
        });
        let atlas = lines
            .iter()
            .find(|l| l.process.name == "Atlas")
            .expect("Atlas groups its helpers");
        assert_eq!(atlas.process.pid, 101);
        assert_eq!(atlas.process.cpu, Some(50.));
        assert!(lines.iter().all(|l| l.process.app.is_some()));
        assert!(lines.iter().any(|l| l.count > 1 && l.process.cpu.is_none()));
    }

    #[test]
    fn search_matches_name_pid_and_user() {
        let model = model();
        let find = |query: &str| {
            pids(&model.lines(&Order {
                query: query.into(),
                ..Order::default()
            }))
        };
        assert_eq!(find("atlas"), vec![102, 101]);
        assert!(find("nomatch").is_empty());
        assert!(find("101").contains(&101));
        assert!(!find("root").is_empty());
    }

    #[test]
    fn subject_keys_round_trip() {
        for subject in [Subject::Process(42, 7), Subject::App("Atlas: Beta".into())] {
            assert_eq!(Subject::parse(&subject.key()), Some(subject));
        }
        assert_eq!(Subject::parse("pid:x:1"), None);
    }
}
