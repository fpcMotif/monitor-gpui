import { expect, open, test } from "nsh/test";

const UNREADABLE = ["row-302", "row-402"];
const READABLE = ["row-1", "row-101", "row-102", "row-201", "row-301", "row-401"];

function fixture() {
  return open("./App.tsx", {
    width: 1000,
    height: 680,
    platform: "macos",
    colorScheme: "dark",
    modules: { "monitor-native": { "Launch.fixture": true } },
  });
}

type App = Awaited<ReturnType<typeof fixture>>;

function top(app: App, id: string): number {
  const box = app.layout(`id:${id}`);
  if (box === null) throw new Error(`${id} is not on screen`);
  return box.y;
}

function expectBelow(app: App, below: string[], above: string[]) {
  for (const low of below) for (const high of above) expect(top(app, low)).toBeGreaterThan(top(app, high));
}

test("search filters processes and shows the empty state", async () => {
  const app = await fixture();
  await app.waitFor("id:row-201");
  await app.type("id:search", "atlas");
  await app.waitFor("id:row-201", { state: "gone" });
  expect(app.shows("id:row-101")).toBe(true);
  await app.clear("id:search");
  await app.type("id:search", "nomatch");
  await app.waitFor("text:No matching processes");
});

test("apps groups helpers and processes restores rows", async () => {
  const app = await fixture();
  await app.press("id:apps");
  await app.waitFor("id:row-102", { state: "gone" });
  expect(app.accessibility("id:cpu-101")?.label).toBe("50.0");
  expect(app.shows("id:row-1")).toBe(false);
  await app.press("id:processes");
  await app.waitFor("id:row-102");
  expect(app.shows("id:row-1")).toBe(true);
});

test("cpu sort reverses the visible row order", async () => {
  const app = await fixture();
  await app.waitFor("id:row-201");
  expect(top(app, "row-101")).toBeLessThan(top(app, "row-201"));
  await app.press("id:sort-cpu");
  await app.waitUntil(() => top(app, "row-101") > top(app, "row-201"));
});

test("unknown values sort last in both directions", async () => {
  const app = await fixture();
  await app.waitFor("id:row-302");
  for (const header of ["sort-cpu", "sort-memory", "sort-threads"]) {
    if (header !== "sort-cpu") await app.press(`id:${header}`);
    expectBelow(app, UNREADABLE, READABLE);
    await app.press(`id:${header}`);
    expectBelow(app, UNREADABLE, READABLE);
  }
  expect(app.accessibility("id:cpu-302")?.label).toBe("—");
});

test("a row opens the detail sheet and close dismisses it", async () => {
  const app = await fixture();
  await app.press("id:row-101");
  await app.waitFor("id:detail");
  expect(app.accessibility("id:detail-pid")?.label).toBe("101");
  expect(app.accessibility("id:detail-memory")?.label).toBe("500.0 MB");
  await app.press("id:detail-close");
  await app.waitFor("id:detail", { state: "gone" });
});

test("an app's member opens that process", async () => {
  const app = await fixture();
  await app.press("id:apps");
  await app.press("id:row-101");
  await app.waitFor("id:detail-count");
  expect(app.accessibility("id:detail-count")?.label).toBe("2 processes");
  await app.press("id:detail-member-102");
  await app.waitUntil(() => app.accessibility("id:detail-pid")?.label === "102");
});

test("the memory view hides the cpu panel and sorts by memory", async () => {
  const app = await fixture();
  expect(app.shows("id:panel-cpu")).toBe(true);
  await app.press("id:view");
  await app.press("id:view-memory");
  await app.waitFor("id:panel-cpu", { state: "gone" });
  expect(app.shows("id:panel-memory")).toBe(true);
  expect(top(app, "row-1")).toBeLessThan(top(app, "row-102"));
});

test("pause and the interval menu update the status line", async () => {
  const app = await fixture();
  await app.press("id:pause-toolbar");
  await app.waitFor("label:/^Paused · /");
  await app.press("id:interval");
  await app.press("id:rate-2");
  await app.waitFor("label:/120s window · Fixture$/");
});
