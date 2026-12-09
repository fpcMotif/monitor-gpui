import { batch, cleanup, computed, signal, untracked } from "nsh";
import type { Dashboard, SortKey, View } from "monitor-native";

export interface Layout {
  cpu: boolean;
  memory: boolean;
  disk: boolean;
  network: boolean;
  cpuColumn: boolean;
  memoryColumn: boolean;
  threads: boolean;
  pid: boolean;
  user: boolean;
}

export const LAYOUTS: { id: string; label: string; layout: Layout }[] = [
  {
    id: "view-all",
    label: "All",
    layout: { cpu: true, memory: true, disk: true, network: true, cpuColumn: true, memoryColumn: true, threads: true, pid: true, user: true },
  },
  {
    id: "view-memory",
    label: "Memory",
    layout: { cpu: false, memory: true, disk: false, network: false, cpuColumn: false, memoryColumn: true, threads: false, pid: false, user: false },
  },
  {
    id: "view-processes",
    label: "Processes",
    layout: { cpu: false, memory: false, disk: false, network: false, cpuColumn: true, memoryColumn: true, threads: false, pid: true, user: true },
  },
];

export const INTERVALS = [0.5, 1, 2, 5];

export const SORT_KEYS: SortKey[] = ["name", "cpu", "memory", "threads", "pid"];

const anyPanel = (layout: Layout) => layout.cpu || layout.memory || layout.disk || layout.network;

export type Menu = "view" | "interval" | null;

export function createMonitor(dashboard: Dashboard, options: { fixture: boolean; live: boolean }) {
  const fixture = options.fixture;
  const version = signal(0);
  const paused = signal(false);
  const interval = signal(1);
  const apps = signal(false);
  const sort = signal<SortKey>("cpu");
  const descending = signal(true);
  const query = signal("");
  const layout = signal(LAYOUTS[0]!.layout);
  const showCharts = signal(true);
  const menu = signal<Menu>(null);
  const selected = signal<string | null>(null);

  const view = computed<View>(() => ({ query: query(), apps: apps(), sort: sort(), descending: descending() }));
  const rows = computed(() => {
    version();
    return dashboard.rows(view());
  });
  const totals = computed(() => {
    version();
    return dashboard.totals();
  });
  const charts = computed(() => {
    version();
    return dashboard.charts();
  });
  const detail = computed(() => {
    version();
    const key = selected();
    return key === null ? null : dashboard.detail(key, view());
  });

  let alive = true;
  let timer: ReturnType<typeof setTimeout> | undefined;
  async function tick() {
    if (!untracked(paused)) {
      try {
        await dashboard.sample();
        if (alive && !untracked(paused)) version.update((v) => v + 1);
      } catch (error) {
        console.error(error);
      }
    }
    if (alive) timer = setTimeout(() => void tick(), untracked(interval) * 1000);
  }
  if (options.live) void tick();
  cleanup(() => {
    alive = false;
    if (timer !== undefined) clearTimeout(timer);
  });

  return {
    fixture,
    version,
    paused,
    interval,
    apps,
    sort,
    descending,
    query,
    layout,
    showCharts,
    menu,
    selected,
    rows,
    totals,
    charts,
    detail,
    trend: (key: string) => {
      version();
      return dashboard.trend(key);
    },
    sampleNow: async () => {
      await dashboard.sample();
      version.update((v) => v + 1);
    },
    hold: () => paused.set(true),
    togglePause: () => paused.update((p) => !p),
    toggleCharts: () => showCharts.update((s) => !s),
    toggleMenu: (which: Exclude<Menu, null>) => menu.update((m) => (m === which ? null : which)),
    setApps: (value: boolean) =>
      batch(() => {
        apps.set(value);
        selected.set(null);
      }),
    chooseSort: (key: SortKey) =>
      batch(() => {
        descending.set(untracked(sort) === key ? !untracked(descending) : key !== "name");
        sort.set(key);
      }),
    applyLayout: (next: Layout) =>
      batch(() => {
        if (next.memory && !next.cpu) {
          sort.set("memory");
          descending.set(true);
        }
        layout.set(next);
        showCharts.set(anyPanel(next));
        menu.set(null);
      }),
    chooseInterval: (seconds: number) =>
      batch(() => {
        interval.set(seconds);
        menu.set(null);
        dashboard.clearHistory();
        version.update((v) => v + 1);
      }),
    pauseFromMenu: () =>
      batch(() => {
        paused.update((p) => !p);
        menu.set(null);
      }),
    toggleRow: (key: string) => selected.update((current) => (current === key ? null : key)),
    openMember: (pid: number) => selected.set(dashboard.memberKey(pid)),
    closeDetail: () => selected.set(null),
    dismiss: () => {
      if (untracked(menu) !== null) menu.set(null);
      else selected.set(null);
    },
    anyPanel,
  };
}

export type Monitor = ReturnType<typeof createMonitor>;
