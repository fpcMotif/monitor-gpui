export const HISTORY_LIMIT = 60;
export const PROTOCOL_VERSION = 1;

export type ProcessSample = {
  pid: number;
  parent: number | null;
  startTime: number;
  name: string;
  app: string | null;
  cpu: number;
  memory: number;
  threads: number | null;
  user: string;
};

export type Snapshot = {
  protocol: number;
  sequence: number;
  sampledAt: number;
  cpu: number;
  usedMemory: number;
  totalMemory: number;
  diskReadPerSec: number;
  diskWritePerSec: number;
  networkRxPerSec: number;
  networkTxPerSec: number;
  uptime: number;
  cores: number;
  processes: ProcessSample[];
  unavailable?: string;
  fixture?: boolean;
};

export type SortKey = "name" | "cpu" | "memory" | "threads" | "pid";
export type ViewMode = "all" | "memory" | "processes";
export type RowKind = "process" | "app";

export type Row = {
  key: string;
  kind: RowKind;
  name: string;
  pid: number;
  startTime: number;
  parent: number | null;
  app: string | null;
  cpu: number;
  memory: number;
  threads: number | null;
  user: string;
  count: number;
  memberKeys: string[];
};

export type Detail =
  | { kind: "process"; pid: number; startTime: number }
  | { kind: "app"; name: string };

export type Controls = {
  apps: boolean;
  paused: boolean;
  showCharts: boolean;
  view: ViewMode;
  interval: number;
  query: string;
  sort: SortKey;
  descending: boolean;
  detail: Detail | null;
};

export type Histories = {
  system: {
    cpu: number[];
    memory: number[];
    diskRead: number[];
    diskWrite: number[];
    networkRx: number[];
    networkTx: number[];
  };
  processes: Record<string, { cpu: number[]; memory: number[] }>;
  apps: Record<string, { cpu: number[]; memory: number[] }>;
};

export function processKey(process: Pick<ProcessSample, "pid" | "startTime">): string {
  return `${process.pid}:${process.startTime}`;
}

export function appKey(name: string): string {
  return `app:${name}`;
}

export function initialControls(): Controls {
  return {
    apps: false,
    paused: false,
    showCharts: true,
    view: "all",
    interval: 1,
    query: "",
    sort: "cpu",
    descending: true,
    detail: null,
  };
}

export function emptyHistories(): Histories {
  return {
    system: {
      cpu: [],
      memory: [],
      diskRead: [],
      diskWrite: [],
      networkRx: [],
      networkTx: [],
    },
    processes: {},
    apps: {},
  };
}

function push(history: number[], value: number): number[] {
  const next = history.length === HISTORY_LIMIT ? history.slice(1) : history.slice();
  next.push(value);
  return next;
}

export function acceptSnapshot(histories: Histories, snapshot: Snapshot): Histories {
  const processes: Histories["processes"] = {};
  const apps: Histories["apps"] = {};
  const totals = new Map<string, { cpu: number; memory: number }>();
  for (const process of snapshot.processes) {
    const key = processKey(process);
    const prior = histories.processes[key] ?? { cpu: [], memory: [] };
    processes[key] = {
      cpu: push(prior.cpu, process.cpu),
      memory: push(prior.memory, process.memory),
    };
    if (process.app) {
      const total = totals.get(process.app) ?? { cpu: 0, memory: 0 };
      total.cpu += process.cpu;
      total.memory += process.memory;
      totals.set(process.app, total);
    }
  }
  for (const [name, total] of totals) {
    const prior = histories.apps[name] ?? { cpu: [], memory: [] };
    apps[name] = {
      cpu: push(prior.cpu, total.cpu),
      memory: push(prior.memory, total.memory),
    };
  }
  return {
    system: {
      cpu: push(histories.system.cpu, snapshot.cpu),
      memory: push(histories.system.memory, snapshot.usedMemory),
      diskRead: push(histories.system.diskRead, snapshot.diskReadPerSec),
      diskWrite: push(histories.system.diskWrite, snapshot.diskWritePerSec),
      networkRx: push(histories.system.networkRx, snapshot.networkRxPerSec),
      networkTx: push(histories.system.networkTx, snapshot.networkTxPerSec),
    },
    processes,
    apps,
  };
}

export function clearHistories(): Histories {
  return emptyHistories();
}

function matches(row: Row, query: string): boolean {
  if (!query) {
    return true;
  }
  const needle = query.toLowerCase();
  return (
    row.name.toLowerCase().includes(needle) ||
    String(row.pid).includes(needle) ||
    row.user.toLowerCase().includes(needle)
  );
}

export function deriveRows(snapshot: Snapshot, controls: Controls): Row[] {
  const source = controls.apps
    ? groupApps(snapshot.processes)
    : snapshot.processes.map(processRow);
  const rows = source.filter((row) => matches(row, controls.query));
  rows.sort((left, right) => compareRows(left, right, controls));
  return rows;
}

function processRow(process: ProcessSample): Row {
  return {
    key: processKey(process),
    kind: "process",
    name: process.name,
    pid: process.pid,
    startTime: process.startTime,
    parent: process.parent,
    app: process.app,
    cpu: process.cpu,
    memory: process.memory,
    threads: process.threads,
    user: process.user,
    count: 1,
    memberKeys: [processKey(process)],
  };
}

function groupApps(processes: ProcessSample[]): Row[] {
  const groups = new Map<string, Row>();
  for (const process of processes) {
    if (!process.app) {
      continue;
    }
    const existing = groups.get(process.app);
    if (!existing) {
      groups.set(process.app, {
        ...processRow(process),
        key: appKey(process.app),
        kind: "app",
        name: process.app,
      });
      continue;
    }
    existing.cpu += process.cpu;
    existing.memory += process.memory;
    existing.threads =
      existing.threads == null || process.threads == null
        ? null
        : existing.threads + process.threads;
    if (process.pid < existing.pid) {
      existing.pid = process.pid;
      existing.startTime = process.startTime;
      existing.parent = process.parent;
      existing.user = process.user;
    }
    existing.count += 1;
    existing.memberKeys.push(processKey(process));
  }
  return [...groups.values()];
}

function compareRows(left: Row, right: Row, controls: Controls): number {
  const direction = controls.descending ? -1 : 1;
  const primary = compareField(left, right, controls.sort) * direction;
  return primary || left.pid - right.pid;
}

function compareField(left: Row, right: Row, sort: SortKey): number {
  switch (sort) {
    case "name":
      return left.name.toLowerCase().localeCompare(right.name.toLowerCase());
    case "cpu":
      return left.cpu - right.cpu;
    case "memory":
      return left.memory - right.memory;
    case "threads":
      return (left.threads ?? -1) - (right.threads ?? -1);
    case "pid":
      return left.pid - right.pid;
  }
}

export function toggleSort(controls: Controls, sort: SortKey): Pick<Controls, "sort" | "descending"> {
  if (controls.sort === sort) {
    return { sort, descending: !controls.descending };
  }
  return { sort, descending: sort !== "name" };
}

export function retainDetail(
  detail: Detail | null,
  snapshot: Snapshot,
  rows: Row[],
  apps: boolean,
): Detail | null {
  if (!detail) {
    return null;
  }
  if (detail.kind === "app") {
    return apps && rows.some((row) => row.kind === "app" && row.name === detail.name)
      ? detail
      : null;
  }
  const alive = snapshot.processes.some(
    (process) => process.pid === detail.pid && process.startTime === detail.startTime,
  );
  if (!alive) {
    return null;
  }
  if (apps) {
    return detail;
  }
  return rows.some(
    (row) => row.pid === detail.pid && row.startTime === detail.startTime,
  )
    ? detail
    : null;
}

export function layoutFor(view: ViewMode): {
  cpu: boolean;
  memory: boolean;
  disk: boolean;
  network: boolean;
  cpuColumn: boolean;
  memoryColumn: boolean;
  threads: boolean;
  pid: boolean;
  user: boolean;
} {
  if (view === "memory") {
    return {
      cpu: false,
      memory: true,
      disk: false,
      network: false,
      cpuColumn: false,
      memoryColumn: true,
      threads: false,
      pid: false,
      user: false,
    };
  }
  if (view === "processes") {
    return {
      cpu: false,
      memory: false,
      disk: false,
      network: false,
      cpuColumn: true,
      memoryColumn: true,
      threads: false,
      pid: true,
      user: true,
    };
  }
  return {
    cpu: true,
    memory: true,
    disk: true,
    network: true,
    cpuColumn: true,
    memoryColumn: true,
    threads: true,
    pid: true,
    user: true,
  };
}

export function fixtureSnapshot(sequence = 1): Snapshot {
  return {
    protocol: PROTOCOL_VERSION,
    sequence,
    sampledAt: 1_000 + sequence,
    cpu: 58,
    usedMemory: 12_000_000_000,
    totalMemory: 32_000_000_000,
    diskReadPerSec: 1_500_000,
    diskWritePerSec: 500_000,
    networkRxPerSec: 100_000,
    networkTxPerSec: 50_000,
    uptime: 86_400,
    cores: 12,
    fixture: true,
    processes: [
      {
        pid: 101,
        parent: null,
        startTime: 1_000,
        name: "Atlas",
        app: "Atlas",
        cpu: 35,
        memory: 500_000_000,
        threads: 12,
        user: "demo",
      },
      {
        pid: 102,
        parent: 101,
        startTime: 1_001,
        name: "Atlas Helper",
        app: "Atlas",
        cpu: 15,
        memory: 100_000_000,
        threads: 6,
        user: "demo",
      },
      {
        pid: 201,
        parent: null,
        startTime: 2_000,
        name: "Terminal",
        app: "Terminal",
        cpu: 5,
        memory: 50_000_000,
        threads: 4,
        user: "demo",
      },
      {
        pid: 1,
        parent: null,
        startTime: 1,
        name: "kernel_task",
        app: null,
        cpu: 3,
        memory: 200_000_000,
        threads: 2,
        user: "root",
      },
    ],
  };
}
