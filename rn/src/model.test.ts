import {
  acceptSnapshot,
  deriveRows,
  emptyHistories,
  fixtureSnapshot,
  HISTORY_LIMIT,
  initialControls,
  retainDetail,
  toggleSort,
  type Histories,
} from "./model";

describe("fixture dashboard model", () => {
  test("search filters processes and names the empty result", () => {
    const snapshot = fixtureSnapshot();
    const atlas = deriveRows(snapshot, { ...initialControls(), query: "atlas" });
    expect(atlas.map((row) => row.name)).toEqual(["Atlas", "Atlas Helper"]);

    const empty = deriveRows(snapshot, { ...initialControls(), query: "nomatch" });
    expect(empty).toEqual([]);
  });

  test("apps group helpers and hide processes without an app", () => {
    const rows = deriveRows(fixtureSnapshot(), { ...initialControls(), apps: true });
    expect(rows.map((row) => [row.name, row.cpu, row.count])).toEqual([
      ["Atlas", 50, 2],
      ["Terminal", 5, 1],
    ]);
    expect(rows.every((row) => row.kind === "app")).toBe(true);
  });

  test("cpu sort reverses and keeps pid as the tie break", () => {
    const snapshot = fixtureSnapshot();
    const descending = deriveRows(snapshot, initialControls()).map((row) => row.pid);
    expect(descending).toEqual([101, 102, 201, 1]);

    const reversed = toggleSort(initialControls(), "cpu");
    expect(deriveRows(snapshot, { ...initialControls(), ...reversed }).map((row) => row.pid)).toEqual([
      1,
      201,
      102,
      101,
    ]);
  });

  test("interval reset drops history and a new sample starts at one point", () => {
    let histories = acceptSnapshot(emptyHistories(), fixtureSnapshot(1));
    histories = acceptSnapshot(histories, fixtureSnapshot(2));
    expect(histories.system.cpu).toHaveLength(2);

    histories = emptyHistories();
    histories = acceptSnapshot(histories, fixtureSnapshot(3));
    expect(histories.system.cpu).toEqual([58]);
    expect(histories.processes["101:1000"]?.cpu).toEqual([35]);
  });

  test("history stays bounded and does not follow a recycled pid", () => {
    let histories: Histories = emptyHistories();
    for (let sequence = 1; sequence <= HISTORY_LIMIT + 2; sequence += 1) {
      histories = acceptSnapshot(histories, fixtureSnapshot(sequence));
    }
    expect(histories.system.cpu).toHaveLength(HISTORY_LIMIT);

    const recycled = fixtureSnapshot(99);
    recycled.processes = [
      {
        ...recycled.processes[0],
        pid: 101,
        startTime: 9_000,
        name: "Replacement",
        cpu: 1,
      },
    ];
    histories = acceptSnapshot(histories, recycled);
    expect(histories.processes["101:1000"]).toBeUndefined();
    expect(histories.processes["101:9000"]?.cpu).toEqual([1]);
  });

  test("detail stays with the identity and closes when search hides it", () => {
    const snapshot = fixtureSnapshot();
    const detail = { kind: "process" as const, pid: 201, startTime: 2_000 };
    const visible = deriveRows(snapshot, initialControls());
    expect(retainDetail(detail, snapshot, visible, false)).toEqual(detail);

    const hidden = deriveRows(snapshot, { ...initialControls(), query: "nomatch" });
    expect(retainDetail(detail, snapshot, hidden, false)).toBeNull();
  });
});

