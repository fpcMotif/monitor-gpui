import { batch, observable } from "@legendapp/state";
import {
  acceptSnapshot,
  clearHistories,
  deriveRows,
  emptyHistories,
  fixtureSnapshot,
  initialControls,
  retainDetail,
  toggleSort,
  type Detail,
  type Row,
  type Snapshot,
  type SortKey,
  type ViewMode,
} from "./model";

export const snapshot$ = observable<Snapshot>(fixtureSnapshot());
export const controls$ = observable(initialControls());
export const histories$ = observable(emptyHistories());
export const rows$ = observable<Row[]>(deriveRows(fixtureSnapshot(), initialControls()));

function publishRows() {
  const snapshot = snapshot$.peek();
  const controls = controls$.peek();
  const rows = deriveRows(snapshot, controls);
  const detail = retainDetail(controls.detail, snapshot, rows, controls.apps);
  batch(() => {
    rows$.set(rows);
    if (detail !== controls.detail) {
      controls$.detail.set(detail);
    }
  });
}

export function accept(sample: Snapshot) {
  const histories = acceptSnapshot(histories$.peek(), sample);
  batch(() => {
    snapshot$.set(sample);
    histories$.set(histories);
  });
  publishRows();
}

export function setQuery(query: string) {
  controls$.query.set(query);
  publishRows();
}

export function setApps(apps: boolean) {
  batch(() => {
    controls$.apps.set(apps);
    controls$.detail.set(null);
  });
  publishRows();
}

export function chooseSort(sort: SortKey) {
  const next = toggleSort(controls$.peek(), sort);
  batch(() => {
    controls$.sort.set(next.sort);
    controls$.descending.set(next.descending);
  });
  publishRows();
}

export function setView(view: ViewMode) {
  batch(() => {
    controls$.view.set(view);
    controls$.showCharts.set(view !== "processes");
    if (view === "memory") {
      controls$.sort.set("memory");
      controls$.descending.set(true);
    }
  });
  publishRows();
}

export function toggleCharts() {
  controls$.showCharts.set(!controls$.peek().showCharts);
}

export function setPaused(paused: boolean) {
  controls$.paused.set(paused);
}

export function setIntervalSeconds(interval: number) {
  batch(() => {
    controls$.interval.set(interval);
    histories$.set(clearHistories());
  });
}

export function selectRow(row: Row) {
  const current = controls$.detail.peek();
  const next: Detail =
    row.kind === "app"
      ? { kind: "app", name: row.name }
      : { kind: "process", pid: row.pid, startTime: row.startTime };
  const same =
    current?.kind === next.kind &&
    (next.kind === "app"
      ? current.kind === "app" && current.name === next.name
      : current.kind === "process" &&
        current.pid === next.pid &&
        current.startTime === next.startTime);
  controls$.detail.set(same ? null : next);
}

export function dismissDetail() {
  controls$.detail.set(null);
}

export function resetFixture() {
  batch(() => {
    snapshot$.set(fixtureSnapshot());
    controls$.set(initialControls());
    histories$.set(emptyHistories());
  });
  publishRows();
}
