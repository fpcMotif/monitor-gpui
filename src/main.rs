use gpui_kit::{
    component::{Theme, ThemeMode, TitleBar},
    *,
};
use monitor_gpui::{
    metrics::Collector,
    ui::{Monitor, Sort},
};

actions!(monitor, [Quit]);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--probe") {
        let mut collector = Collector::new();
        collector.sample();
        std::thread::sleep(std::time::Duration::from_secs(1));
        match serde_json::to_string(&collector.sample()) {
            Ok(json) => println!("{json}"),
            Err(error) => {
                eprintln!("Cannot serialize sample: {error}");
                std::process::exit(1);
            }
        }
        return;
    }
    if args.iter().any(|arg| arg == "--help") {
        println!(
            "Monitor GPUI\n  --fixture  Show synthetic sample data\n  --probe    Print one live JSON sample and exit\n\nCmd-F search · Space pause · Cmd-1 processes · Cmd-2 apps · Cmd-Q quit"
        );
        return;
    }
    let bench_sorts = match args.iter().position(|arg| arg == "--bench-sort") {
        None => None,
        Some(at) => match args
            .get(at + 1)
            .and_then(|count| count.parse::<usize>().ok())
        {
            Some(count) if count > 0 => Some(count),
            _ => {
                eprintln!("--bench-sort needs a positive count");
                std::process::exit(2);
            }
        },
    };
    let held = bench_sorts.map(|_| {
        let mut collector = Collector::new();
        std::thread::sleep(std::time::Duration::from_secs(1));
        collector.sample()
    });
    let fixture = args.iter().any(|arg| arg == "--fixture");
    gpui_kit::application()
        .with_assets(monitor_gpui::assets::AppAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
            cx.on_action(|_: &Quit, cx: &mut App| cx.quit());
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(size(px(1000.), px(680.)), cx)),
                window_min_size: Some(size(px(820.), px(440.))),
                ..TitleBar::window_options()
            };
            if let Err(error) = cx.open_window(options, |window, cx| {
                window.set_window_title(if fixture {
                    "Monitor GPUI — Fixture"
                } else {
                    "Monitor GPUI"
                });
                Theme::change(ThemeMode::Dark, Some(window), cx);
                window.activate_window();
                let view = cx.new(|cx| Monitor::new(fixture, window, cx));
                if let (Some(sample), Some(total)) = (held, bench_sorts) {
                    view.update(cx, |monitor, cx| monitor.hold(sample, cx));
                    let bench = view.clone();
                    window.on_next_frame(move |window, cx| bench_sort(bench, 0, total, window, cx));
                }
                cx.new(|cx| gpui_kit::component::Root::new(view, window, cx))
            }) {
                eprintln!("Cannot open Monitor: {error}");
                cx.quit();
            }
            cx.activate(true);
        });
}

fn bench_sort(view: Entity<Monitor>, done: usize, total: usize, window: &mut Window, cx: &mut App) {
    if done == total {
        cx.quit();
        return;
    }
    let start = std::time::Instant::now();
    view.update(cx, |monitor, cx| {
        monitor.choose_sort(Sort::ALL[done % Sort::ALL.len()], cx)
    });
    window.draw(cx).clear(cx);
    println!("sort_ms={:.3}", start.elapsed().as_secs_f64() * 1000.);
    window.on_next_frame(move |window, cx| bench_sort(view, done + 1, total, window, cx));
}
