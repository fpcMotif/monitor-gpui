use rune::{Latest, PresentedOutcome, TextEdit, Tx, Waker};

use crate::metrics::{self, Collector, Snapshot};
use crate::model::{self, Detail, Layout, Row, Sort, Trends};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Interval,
    View,
}

struct Bench {
    left: usize,
    done: usize,
    started: bool,
}

pub struct State {
    pub snapshot: Snapshot,
    pub fixture: bool,
    pub search: TextEdit,
    pub apps: bool,
    pub paused: bool,
    pub show_charts: bool,
    pub layout: Layout,
    pub menu: Option<Menu>,
    pub interval: f32,
    pub sort: Sort,
    pub descending: bool,
    pub detail: Option<Detail>,
    pub rows: Vec<Row>,
    pub trends: Trends,
    reads: Latest<(Collector, Snapshot)>,
    collector: Option<Option<Collector>>,
    next_read: f64,
    bench: Option<Bench>,
}

impl State {
    fn new(snapshot: Snapshot, fixture: bool, collector: Option<Option<Collector>>) -> State {
        State {
            snapshot,
            fixture,
            search: TextEdit::new(""),
            apps: false,
            paused: false,
            show_charts: true,
            layout: Layout::ALL,
            menu: None,
            interval: 1.0,
            sort: Sort::Cpu,
            descending: true,
            detail: None,
            rows: Vec::new(),
            trends: Trends::default(),
            reads: Latest::default(),
            collector,
            next_read: 0.0,
            bench: None,
        }
    }

    pub fn live() -> State {
        let empty = Snapshot {
            processes: Vec::new(),
            cpu: 0.0,
            used_memory: 0,
            total_memory: 0,
            cores: 0,
            uptime: 0,
            disk_read_per_sec: 0.0,
            disk_write_per_sec: 0.0,
            network_rx_per_sec: 0.0,
            network_tx_per_sec: 0.0,
            gpu: None,
        };
        State::new(empty, false, Some(None))
    }

    pub fn fixture() -> State {
        let mut s = State::new(metrics::fixture(), true, None);
        for i in 0..model::SLOTS {
            let mut sample = metrics::fixture();
            sample.cpu *= 0.8 + (i as f32 * 0.71).sin().abs() * 0.2;
            s.accept(sample);
        }
        s
    }

    pub fn held(sample: Snapshot, sorts: usize) -> State {
        let mut s = State::new(sample.clone(), false, None);
        s.paused = true;
        s.accept(sample);
        s.bench = Some(Bench {
            left: sorts,
            done: 0,
            started: false,
        });
        s
    }

    pub fn wire(&mut self, waker: Waker) {
        self.reads.set_waker(waker);
    }

    pub fn accept(&mut self, sample: Snapshot) {
        self.trends.accept(&sample);
        self.snapshot = sample;
        self.rebuild();
    }

    pub fn rebuild(&mut self) {
        self.rows = model::rows(
            &self.snapshot.processes,
            self.apps,
            &self.search.text,
            self.sort,
            self.descending,
        );
        self.retain_detail();
    }

    fn retain_detail(&mut self) {
        let visible = match &self.detail {
            None => return,
            Some(Detail::Process { pid, start }) => {
                let same = |p: &crate::metrics::Process| p.pid == *pid && p.start_time == *start;
                self.snapshot.processes.iter().any(same)
                    && (self.apps || self.rows.iter().any(|r| same(&r.process)))
            }
            Some(Detail::App { name }) => {
                self.apps && self.rows.iter().any(|r| &r.process.name == name)
            }
        };
        if !visible {
            self.detail = None;
        }
    }

    pub fn choose_sort(&mut self, sort: Sort) {
        self.descending = if self.sort == sort {
            !self.descending
        } else {
            sort != Sort::Name
        };
        self.sort = sort;
        self.rebuild();
    }

    pub fn set_apps(&mut self, apps: bool) {
        self.apps = apps;
        self.detail = None;
        self.rebuild();
    }

    pub fn toggle_detail(&mut self, detail: Detail) {
        self.detail = (self.detail.as_ref() != Some(&detail)).then_some(detail);
    }

    pub fn open_member(&mut self, pid: u32) {
        if let Some(p) = self.snapshot.processes.iter().find(|p| p.pid == pid) {
            self.detail = Some(Detail::Process {
                pid: p.pid,
                start: p.start_time,
            });
        }
    }

    pub fn toggle_menu(&mut self, menu: Menu) {
        self.menu = (self.menu != Some(menu)).then_some(menu);
    }

    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
        self.menu = None;
    }

    pub fn set_interval(&mut self, seconds: f32) {
        self.interval = seconds;
        self.menu = None;
        self.trends = Trends::default();
    }

    pub fn apply_layout(&mut self, layout: Layout) {
        if layout.memory && !layout.cpu {
            self.sort = Sort::Memory;
            self.descending = true;
            self.rebuild();
        }
        self.layout = layout;
        self.show_charts = layout.any_panel();
        self.menu = None;
    }

    pub fn dismiss(&mut self) {
        if self.menu.is_some() {
            self.menu = None;
        } else {
            self.detail = None;
        }
    }

    fn bench_step(&mut self, tx: &mut Tx) {
        let Some(b) = &mut self.bench else { return };
        if b.left == 0 {
            std::process::exit(0);
        }
        let sort = Sort::ALL[b.done % Sort::ALL.len()];
        b.done += 1;
        let at = rune::time::now();
        self.choose_sort(sort);
        tx.after_presented(move |s: &mut State, outcome, tx| {
            if let PresentedOutcome::Presented(scanout) = outcome {
                let end = scanout.unwrap_or_else(rune::time::now);
                println!(
                    "sort_ms={:.3}",
                    end.saturating_duration_since(at).as_secs_f64() * 1e3
                );
                if let Some(b) = &mut s.bench {
                    b.left -= 1;
                }
            }
            s.bench_step(tx);
        });
    }
}

pub fn poll(s: &mut State, clock: f64, tx: &mut Tx) -> bool {
    if let Some(b) = &mut s.bench
        && !b.started
    {
        b.started = true;
        tx.after_presented(|s: &mut State, _, tx| s.bench_step(tx));
    }
    let mut changed = false;
    if let Some((collector, sample)) = s.reads.take() {
        s.collector = Some(Some(collector));
        if !s.paused {
            s.accept(sample);
            changed = true;
        }
    }
    if !s.paused
        && clock >= s.next_read
        && let Some(collector) = s.collector.take()
    {
        s.next_read = clock + f64::from(s.interval);
        s.reads.request(collector, |collector| {
            let mut collector = collector.unwrap_or_default();
            let sample = collector.sample();
            (collector, sample)
        });
        tx.wake_at(s.next_read);
    }
    changed
}
