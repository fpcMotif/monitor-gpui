import { computed, keymap, List, Text, View, type JSX } from "nsh";
import { Button, Input, TitleBar, Tooltip } from "nsh/base";
import type { Row, SortKey } from "monitor-native";
import { bytes, DASH, rate, scaleMax } from "./format";
import { Icon } from "./Icon";
import { Sparkline } from "./Sparkline";
import { INTERVALS, LAYOUTS, type Monitor } from "./store";

const MONO = "font-mono";
const CPU_FILL = 0.8;
const WASH = 0.24;

function Hint(props: { text: string }) {
  return (
    <Tooltip class="rounded-[4px] border border-border bg-panel px-2 py-1">
      <Text class="text-[11px] text-foreground">{props.text}</Text>
    </Tooltip>
  );
}

function ToolButton(props: { testID: string; label: string; selected: boolean; onPress: () => void; class?: string; children: JSX.Element }) {
  return (
    <Button
      testID={props.testID}
      accessibilityLabel={props.label}
      selected={props.selected}
      tooltip={<Hint text={props.label} />}
      onPress={props.onPress}
      class={`h-[26px] flex-row items-center justify-center gap-1.5 rounded-[5px] border px-2 ${props.selected ? "border-accent bg-accent-soft" : "border-subtle bg-panel"} ${props.class ?? ""}`}
    >
      {props.children}
    </Button>
  );
}

function Segment(props: { testID: string; label: string; selected: boolean; onPress: () => void; class?: string; children: JSX.Element }) {
  return (
    <Button
      testID={props.testID}
      accessibilityLabel={props.label}
      selected={props.selected}
      onPress={props.onPress}
      class={`h-[22px] flex-row items-center rounded-[4px] px-[11px] hover:bg-raised ${props.selected ? "bg-raised" : ""} ${props.class ?? ""}`}
    >
      {props.children}
    </Button>
  );
}

function Label(props: { text: string; selected?: boolean }) {
  return <Text class={`text-[11px] ${props.selected ? "text-foreground" : "text-muted-foreground"}`}>{props.text}</Text>;
}

function Toolbar(props: { monitor: Monitor }) {
  const m = props.monitor;
  return (
    <TitleBar class="h-[38px] shrink-0 flex-row items-center gap-2 border-b border-border bg-panel pl-[80px] pr-2.5">
      <View class="flex-row rounded-[5px] border border-subtle bg-background p-px">
        <Segment testID="processes" label="Show processes" selected={!m.apps()} onPress={() => m.setApps(false)}>
          <Label text="Processes" selected={!m.apps()} />
        </Segment>
        <Segment testID="apps" label="Show apps" selected={m.apps()} onPress={() => m.setApps(true)}>
          <Label text="Apps" selected={m.apps()} />
        </Segment>
      </View>
      <ToolButton testID="pause-toolbar" label={m.paused() ? "Resume updates" : "Pause updates"} selected={m.paused()} onPress={m.togglePause}>
        <Icon glyph={m.paused() ? "play" : "pause"} size={13} tint={m.paused() ? "foreground" : "faint"} />
        <Label text={m.paused() ? "Resume" : "Pause"} selected={m.paused()} />
      </ToolButton>
      <ToolButton testID="charts" label="Toggle resource charts" selected={m.showCharts()} onPress={m.toggleCharts} class="w-7 px-0">
        <Icon glyph="gauge" size={13} tint={m.showCharts() ? "foreground" : "faint"} />
      </ToolButton>
      <ToolButton
        testID="interval"
        label={`Refresh every ${m.interval()} seconds`}
        selected={m.menu() === "interval"}
        onPress={() => m.toggleMenu("interval")}
        class="bg-background"
      >
        <Icon glyph="clock-3" size={13} tint="faint" />
        <Label text={`${m.interval()}s`} selected />
        <Icon glyph="chevron-down" size={13} tint="faint" />
      </ToolButton>
      <ToolButton testID="view" label="Choose dashboard view" selected={m.menu() === "view"} onPress={() => m.toggleMenu("view")}>
        <Label text="View" selected={m.menu() === "view"} />
        <Icon glyph="chevron-down" size={13} tint="faint" />
      </ToolButton>
      <View class="flex-1" />
      <View class="h-[26px] w-[260px] flex-row items-center gap-1.5 rounded-[5px] border border-border bg-background px-2">
        <Icon glyph="search" size={13} tint="faint" />
        <Input
          testID="search"
          accessibilityLabel="Search"
          placeholder="Search"
          value={m.query()}
          onChange={({ value }) => m.query.set(value)}
          class="h-6 min-w-0 flex-1 border-0 bg-transparent p-0 text-[11px] text-foreground placeholder:text-faint"
        />
      </View>
    </TitleBar>
  );
}

function Panel(props: { testID: string; title: string; value: string; children: JSX.Element }) {
  return (
    <View testID={props.testID} accessibilityLabel={props.title} class="h-full min-w-0 flex-1 border-r border-border px-3.5 py-1.5">
      <View class="h-[18px] flex-row justify-between">
        <Text class="text-xs text-muted-foreground">{props.title}</Text>
        <Text class={`text-xs text-foreground ${MONO}`}>{props.value}</Text>
      </View>
      {props.children}
    </View>
  );
}

function Chart(props: { values: () => number[]; tint: Parameters<typeof Sparkline>[0]["tint"]; fill: number; max: () => number; height: number }) {
  return (
    <View class="w-full bg-plot" style={{ height: props.height }}>
      <Sparkline values={props.values} tint={props.tint} fill={props.fill} max={props.max} />
    </View>
  );
}

function SplitChart(props: {
  top: () => number[];
  bottom: () => number[];
  tints: ["data-disk-read" | "data-net-receive", "data-disk-write" | "data-net-send"];
  labels: [string, string];
}) {
  return (
    <View class="relative gap-0.5">
      <Chart values={props.top} tint={props.tints[0]} fill={WASH} max={() => scaleMax(props.top())} height={24} />
      <Chart values={props.bottom} tint={props.tints[1]} fill={WASH} max={() => scaleMax(props.bottom())} height={24} />
      <Text class={`absolute left-[5px] top-0.5 text-[9px] text-muted-foreground ${MONO}`}>{props.labels[0]}</Text>
      <Text class={`absolute left-[5px] top-[28px] text-[9px] text-muted-foreground ${MONO}`}>{props.labels[1]}</Text>
    </View>
  );
}

function Resources(props: { monitor: Monitor }) {
  const m = props.monitor;
  const t = m.totals;
  const c = m.charts;
  const used = () => (t().totalMemory > 0 ? t().usedMemory / t().totalMemory : 0);
  return (
    <View testID="resource-strip" class="h-[82px] shrink-0 flex-row border-b border-border bg-panel">
      <If when={m.layout().cpu}>
        <Panel testID="panel-cpu" title="CPU" value={`${t().cpu.toFixed(0)}%`}>
          <Chart values={() => c().cpu} tint="data-cpu" fill={CPU_FILL} max={() => 100} height={50} />
        </Panel>
      </If>
      <If when={m.layout().memory}>
        <Panel testID="panel-memory" title="Memory" value={bytes(t().usedMemory)}>
          <View class="mt-0.5">
            <Chart values={() => c().memory} tint="data-memory" fill={WASH} max={() => t().totalMemory} height={39} />
          </View>
          <View class="mt-1 h-[5px] flex-row gap-px bg-background">
            <View class="h-full bg-data-memory" style={{ width: `${used() * 100}%` }} />
            <View class="h-full flex-1 bg-data-memory-free" />
          </View>
        </Panel>
      </If>
      <If when={m.layout().disk}>
        <Panel testID="panel-disk" title="Disk" value={rate(t().diskRead + t().diskWrite)}>
          <SplitChart top={() => c().diskRead} bottom={() => c().diskWrite} tints={["data-disk-read", "data-disk-write"]} labels={["R", "W"]} />
        </Panel>
      </If>
      <If when={m.layout().network}>
        <Panel testID="panel-network" title="Network" value={rate(t().networkRx + t().networkTx)}>
          <SplitChart top={() => c().networkRx} bottom={() => c().networkTx} tints={["data-net-receive", "data-net-send"]} labels={["R", "S"]} />
        </Panel>
      </If>
    </View>
  );
}

function Header(props: { monitor: Monitor; testID: string; label: string; width: number; sort: SortKey }) {
  const m = props.monitor;
  const active = () => m.sort() === props.sort;
  return (
    <Button
      testID={props.testID}
      accessibilityLabel={props.label}
      onPress={() => m.chooseSort(props.sort)}
      class="flex-row shrink-0 items-center justify-end gap-[3px] pr-2.5"
      style={{ width: props.width }}
    >
      <Text class="text-[11px] text-muted-foreground">{props.label}</Text>
      <If when={active()}>
        <Icon glyph={m.descending() ? "chevron-down" : "chevron-up"} size={11} tint="muted-foreground" />
      </If>
    </Button>
  );
}

function Cell(props: { width: number; class?: string; children: JSX.Element }) {
  return (
    <View class={`shrink-0 px-2 ${props.class ?? ""}`} style={{ width: props.width }}>
      {props.children}
    </View>
  );
}

function Headers(props: { monitor: Monitor }) {
  const m = props.monitor;
  const l = m.layout;
  return (
    <View class="h-[26px] shrink-0 flex-row items-center border-b border-subtle bg-panel">
      <Button
        testID="sort-name"
        accessibilityLabel={m.apps() ? "App" : "Process"}
        onPress={() => m.chooseSort("name")}
        class="min-w-[130px] flex-1 flex-row items-center gap-[3px] pl-3"
      >
        <Text class="text-[11px] text-muted-foreground">{m.apps() ? "App" : "Process"}</Text>
        <If when={m.sort() === "name"}>
          <Icon glyph={m.descending() ? "chevron-down" : "chevron-up"} size={11} tint="muted-foreground" />
        </If>
      </Button>
      <If when={l().cpuColumn}>
        <Header monitor={m} testID="sort-cpu" label="% CPU" width={76} sort="cpu" />
        <Cell width={95} class="items-center">
          <Text class="text-[11px] text-muted-foreground">CPU history</Text>
        </Cell>
      </If>
      <If when={l().memoryColumn}>
        <Header monitor={m} testID="sort-memory" label="RAM" width={95} sort="memory" />
        <Cell width={95} class="items-center">
          <Text class="text-[11px] text-muted-foreground">RAM history</Text>
        </Cell>
      </If>
      <If when={l().threads}>
        <Header monitor={m} testID="sort-threads" label="Thr" width={55} sort="threads" />
      </If>
      <If when={l().pid}>
        <Header monitor={m} testID="sort-pid" label={m.apps() ? "Procs" : "PID"} width={72} sort="pid" />
      </If>
      <If when={l().user}>
        <Cell width={96}>
          <Text class="text-[11px] text-muted-foreground">User</Text>
        </Cell>
      </If>
    </View>
  );
}

function HistoryCell(props: { values: () => number[] | undefined; tint: "data-net-receive" | "data-memory"; fill: number; max: () => number }) {
  return (
    <View class="w-[95px] shrink-0 items-center">
      <View class="relative h-3 w-[45px] bg-cell">
        <Sparkline values={props.values} tint={props.tint} fill={props.fill} max={props.max} />
      </View>
    </View>
  );
}

function ProcessRow(props: { monitor: Monitor; row: () => Row }) {
  const m = props.monitor;
  const l = m.layout;
  const r = props.row;
  const selected = () => m.selected() === r().key;
  const trend = computed(() => m.trend(r().key));
  const cpu = () => (r().cpu == null ? DASH : r().cpu!.toFixed(1));
  const memory = () => (r().memory == null ? DASH : bytes(r().memory!));
  return (
    <Button
      testID={`row-${r().pid}`}
      accessibilityLabel={r().name}
      role="row"
      selected={selected()}
      onPress={() => m.toggleRow(r().key)}
      class={`h-7 w-full flex-row items-center hover:bg-raised ${selected() ? "bg-accent-soft" : ""}`}
    >
      <View class="min-w-[130px] flex-1 flex-row items-center gap-[9px] overflow-hidden pl-3">
        <View class="size-[14px] shrink-0 items-center justify-center rounded-[3px] bg-faint">
          <Icon glyph={r().app ? "app-window" : "terminal"} size={11} tint="foreground" />
        </View>
        <Text class="min-w-0 shrink truncate text-xs text-foreground">{r().name}</Text>
      </View>
      <If when={l().cpuColumn}>
        <View testID={`cpu-${r().pid}`} accessibilityLabel={cpu()} class="w-[76px] shrink-0 items-end pr-2.5">
          <Text class={`text-[11px] ${selected() ? "text-foreground" : "text-muted-foreground"} ${MONO}`}>{cpu()}</Text>
        </View>
        <HistoryCell values={() => trend()?.cpu} tint="data-net-receive" fill={0} max={() => 100} />
      </If>
      <If when={l().memoryColumn}>
        <View testID={`memory-${r().pid}`} accessibilityLabel={memory()} class="w-[95px] shrink-0 items-end px-2">
          <Text class={`text-[11px] ${selected() ? "text-foreground" : "text-muted-foreground"} ${MONO}`}>{memory()}</Text>
        </View>
        <HistoryCell values={() => trend()?.memory} tint="data-memory" fill={WASH} max={() => scaleMax(trend()?.memory ?? [])} />
      </If>
      <If when={l().threads}>
        <Cell width={55} class="items-end">
          <Text class={`text-[11px] text-muted-foreground ${MONO}`}>{r().threads == null ? DASH : String(r().threads)}</Text>
        </Cell>
      </If>
      <If when={l().pid}>
        <Cell width={72} class="items-end">
          <Text class={`text-[11px] text-muted-foreground ${MONO}`}>{m.apps() ? String(r().count) : String(r().pid)}</Text>
        </Cell>
      </If>
      <If when={l().user}>
        <Cell width={96}>
          <Text class={`truncate text-[11px] text-muted-foreground ${MONO}`}>{r().user}</Text>
        </Cell>
      </If>
    </Button>
  );
}

function ProcessList(props: { monitor: Monitor }) {
  const m = props.monitor;
  return (
    <View class="min-h-0 flex-1 overflow-hidden">
      <List
        testID="process-list"
        each={m.rows()}
        keyExtractor={(row) => row.key}
        estimatedItemSize={28}
        class="min-h-0 w-full flex-1"
        empty={
          <View testID="empty" accessibilityLabel="No matching processes" class="h-[200px] items-center justify-center">
            <Text class="text-xs text-muted-foreground">{m.totals().ready ? "No matching processes" : "Collecting system metrics…"}</Text>
          </View>
        }
      >
        {(row) => <ProcessRow monitor={m} row={row} />}
      </List>
    </View>
  );
}

function Footer(props: { monitor: Monitor }) {
  const m = props.monitor;
  const t = m.totals;
  const status = () =>
    `${m.paused() ? "Paused · " : ""}System ${t().cpu.toFixed(1)}% · ${t().cores} cores · up ${Math.floor(t().uptime / 3600)}h ${Math.floor(t().uptime / 60) % 60}m · ${60 * m.interval()}s window${m.fixture ? " · Fixture" : ""}`;
  return (
    <View testID="status" accessibilityLabel={status()} class="h-[30px] shrink-0 flex-row items-center justify-between border-t border-border bg-panel px-3">
      <Text class="text-xs text-foreground">{`${m.rows().length} ${m.apps() ? "apps" : "processes"}`}</Text>
      <Text class={`text-[11px] text-faint ${MONO}`}>{status()}</Text>
    </View>
  );
}

function Popup(props: { left: number; width: number; children: JSX.Element }) {
  return (
    <View class="absolute top-[35px] rounded-md border border-border bg-panel p-1 shadow-lg" style={{ left: props.left, width: props.width }}>
      {props.children}
    </View>
  );
}

function ViewMenu(props: { monitor: Monitor }) {
  const m = props.monitor;
  return (
    <Popup left={430} width={168}>
      {LAYOUTS.map((preset) => (
        <Segment testID={preset.id} label={preset.label} selected={false} onPress={() => m.applyLayout(preset.layout)} class="w-full">
          <Label text={preset.label} />
        </Segment>
      ))}
    </Popup>
  );
}

function IntervalMenu(props: { monitor: Monitor }) {
  const m = props.monitor;
  return (
    <Popup left={330} width={175}>
      {INTERVALS.map((seconds) => (
        <Segment
          testID={`rate-${seconds}`}
          label={`Refresh every ${seconds} seconds`}
          selected={m.interval() === seconds}
          onPress={() => m.chooseInterval(seconds)}
          class="w-full"
        >
          <Label text={`${m.interval() === seconds ? "✓" : "  "} ${seconds} seconds`} selected={m.interval() === seconds} />
        </Segment>
      ))}
      <View class="my-1 h-px bg-border" />
      <Segment testID="pause" label={m.paused() ? "Resume updates" : "Pause updates"} selected={m.paused()} onPress={m.pauseFromMenu} class="w-full">
        <Label text={m.paused() ? "Resume updates" : "Pause updates"} selected={m.paused()} />
      </Segment>
    </Popup>
  );
}

function DetailSheet(props: { monitor: Monitor }) {
  const m = props.monitor;
  const d = () => m.detail()!;
  return (
    <View testID="detail" accessibilityLabel={d().name} class="absolute bottom-[30px] left-0 right-0 h-[196px] border-t border-border bg-panel shadow-lg">
      <View class="h-7 shrink-0 flex-row items-center justify-between border-b border-subtle px-3">
        <View class="min-w-0 flex-row items-center gap-2">
          <Text testID="detail-name" accessibilityLabel={d().name} class="text-xs text-foreground">
            {d().name}
          </Text>
          <If when={d().count != null}>
            <Text testID="detail-count" accessibilityLabel={`${d().count} processes`} class="text-[11px] text-muted-foreground">
              {`${d().count} processes`}
            </Text>
          </If>
        </View>
        <Button testID="detail-close" accessibilityLabel="Close detail" onPress={m.closeDetail} class="size-5 items-center justify-center rounded hover:bg-raised">
          <Text class="text-xs text-muted-foreground">×</Text>
        </Button>
      </View>
      <View class="min-h-0 flex-1 flex-row">
        <View class="w-[280px] shrink-0 gap-0.5 px-3 py-2">
          {d().facts.map((fact) => (
            <View testID={fact.id} accessibilityLabel={fact.value} class="h-[18px] flex-row items-center justify-between">
              <Text class="text-[11px] text-muted-foreground">{fact.label}</Text>
              <Text class={`text-[11px] text-foreground ${MONO}`}>{fact.value}</Text>
            </View>
          ))}
        </View>
        <View class="min-w-0 flex-1 gap-1.5 px-3 py-2">
          <DetailPlot testID="detail-cpu-history" label="CPU" values={() => d().trend?.cpu} tint="data-cpu" max={() => 100} />
          <DetailPlot
            testID="detail-memory-history"
            label="Memory"
            values={() => d().trend?.memory}
            tint="data-memory"
            max={() => scaleMax(d().trend?.memory ?? [])}
          />
        </View>
        <If when={d().members.length > 0}>
          <View class="h-full w-[320px] shrink-0 overflow-hidden border-l border-subtle py-1">
            {d().members.map((member) => (
              <Button
                testID={`detail-member-${member.pid}`}
                accessibilityLabel={member.name}
                onPress={() => m.openMember(member.pid)}
                class="h-[22px] flex-row items-center gap-2 px-2.5 hover:bg-raised"
              >
                <Text class="min-w-0 flex-1 truncate text-[11px] text-foreground">{member.name}</Text>
                <Text class={`w-[52px] text-right text-[11px] text-muted-foreground ${MONO}`}>{String(member.pid)}</Text>
                <Text class={`w-[52px] text-right text-[11px] text-muted-foreground ${MONO}`}>
                  {member.cpu == null ? DASH : member.cpu.toFixed(1)}
                </Text>
              </Button>
            ))}
          </View>
        </If>
      </View>
    </View>
  );
}

function DetailPlot(props: { testID: string; label: string; values: () => number[] | undefined; tint: "data-cpu" | "data-memory"; max: () => number }) {
  return (
    <View testID={props.testID} accessibilityLabel={props.label} class="min-h-0 flex-1 gap-0.5">
      <Text class="text-[10px] text-muted-foreground">{props.label}</Text>
      <View class="relative min-h-[28px] flex-1 bg-plot">
        <Sparkline values={props.values} tint={props.tint} fill={WASH} max={props.max} />
      </View>
    </View>
  );
}

export function MonitorView(props: { monitor: Monitor }) {
  const m = props.monitor;
  keymap.bind({
    "mod+1": () => m.setApps(false),
    "mod+2": () => m.setApps(true),
    escape: m.dismiss,
  });
  keymap.bind("space", m.togglePause, { when: "notEditing" });
  return (
    <View class="relative flex-1 bg-background">
      <Toolbar monitor={m} />
      <If when={m.showCharts() && m.anyPanel(m.layout())}>
        <Resources monitor={m} />
      </If>
      <Headers monitor={m} />
      <ProcessList monitor={m} />
      <Footer monitor={m} />
      <If when={m.menu() === "interval"}>
        <IntervalMenu monitor={m} />
      </If>
      <If when={m.menu() === "view"}>
        <ViewMenu monitor={m} />
      </If>
      <If when={m.detail() !== null}>
        <DetailSheet monitor={m} />
      </If>
    </View>
  );
}
