import { mount } from "nsh";
import { Window } from "nsh/desktop";
import { Bench, Dashboard, Launch } from "monitor-native";
import { MonitorView } from "./src/Monitor";
import { createMonitor, SORT_KEYS, type Monitor } from "./src/store";

async function benchSort(monitor: Monitor, total: number) {
  monitor.hold();
  await monitor.sampleNow();
  await new Promise((resolve) => setTimeout(resolve, 1000));
  await monitor.sampleNow();
  for (let done = 0; done < total; done++) {
    Bench.start();
    monitor.chooseSort(SORT_KEYS[done % SORT_KEYS.length]!);
    await Bench.mark();
  }
  Bench.finish();
}

function App() {
  const fixture = Launch.fixture();
  const sorts = Bench.sorts();
  const monitor = createMonitor(fixture ? Dashboard.fixture() : new Dashboard(), { fixture, live: !fixture && sorts === null });
  if (sorts !== null) void benchSort(monitor, sorts);
  return <MonitorView monitor={monitor} />;
}

mount(() => (
  <Window
    id="main"
    title={Launch.fixture() ? "Monitor NSH — Fixture" : "Monitor NSH"}
    defaultSize={{ width: 1000, height: 680 }}
    minSize={{ width: 820, height: 440 }}
    titleBar={{ style: "hidden", height: 38 }}
  >
    {App}
  </Window>
));
