#[path = "../../src/metrics.rs"]
mod metrics;
mod model;
mod state;
mod view;

#[cfg(test)]
mod tests;

use std::sync::OnceLock;
use std::time::Duration;

use rune::{AppSpec, Key, KeyEvent, Tx};

use crate::metrics::{Collector, Snapshot};
use crate::state::State;

static HELD: OnceLock<(Snapshot, usize)> = OnceLock::new();

pub fn app(title: &'static str, init: fn() -> State) -> rune::App<State> {
    rune::App::new(AppSpec {
        setup: Some(|s: &mut State, waker| s.wire(waker)),
        poll: Some(state::poll),
        on_key: Some(on_key),
        min_size: Some((820.0, 440.0)),
        ..AppSpec::new(title, (1000.0, 680.0), init, view::view)
    })
}

fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.is_command('f') {
        tx.focus(view::SEARCH, false);
    } else if ev.is_command('1') {
        s.set_apps(false);
    } else if ev.is_command('2') {
        s.set_apps(true);
    } else if ev.key == Key::Escape {
        s.dismiss();
    } else if ev.key == Key::Text(" ".to_owned()) && !ev.mods.cmd {
        s.toggle_pause();
    } else {
        return false;
    }
    true
}

fn bench_sorts(args: &[String]) -> Option<usize> {
    let at = args.iter().position(|arg| arg == "--bench-sort")?;
    match args
        .get(at + 1)
        .and_then(|count| count.parse::<usize>().ok())
    {
        Some(count) if count > 0 => Some(count),
        _ => {
            eprintln!("--bench-sort needs a positive count");
            std::process::exit(2);
        }
    }
}

fn main() {
    rune::prewarm_gpu();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--help") {
        println!(
            "Monitor Rune\n  --fixture        Show synthetic sample data\n  --bench-sort N   Sort N times on one held sample and print sort_ms= per sort\n\nCmd-F search · Space pause · Cmd-1 processes · Cmd-2 apps · Cmd-Q quit"
        );
        return;
    }
    if let Some(sorts) = bench_sorts(&args) {
        let mut collector = Collector::new();
        std::thread::sleep(Duration::from_secs(1));
        HELD.get_or_init(|| (collector.sample(), sorts));
        app("Monitor Rune", || {
            let (sample, sorts) = HELD
                .get()
                .expect("main holds a sample before the app starts");
            State::held(sample.clone(), *sorts)
        })
        .run();
    } else if args.iter().any(|arg| arg == "--fixture") {
        app("Monitor Rune — Fixture", State::fixture).run();
    } else {
        app("Monitor Rune", State::live).run();
    }
}
