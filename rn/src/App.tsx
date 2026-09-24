import { LegendList } from "@legendapp/list/react-native";
import { useValue } from "@legendapp/state/react";
import { useCallback, useEffect, useRef } from "react";
import {
  DeviceEventEmitter,
  Pressable,
  StyleSheet,
  Text,
  TextInput,
  View,
  type TextStyle,
  type ViewStyle,
} from "react-native";
import { sampleCollector } from "./collector";
import { bytes, cpuLabel, optional, rate } from "./format";
import { layoutFor, type Row, type SortKey } from "./model";
import { Sparkline } from "./Sparkline";
import {
  chooseSort,
  accept,
  controls$,
  dismissDetail,
  histories$,
  rows$,
  selectRow,
  setApps,
  setIntervalSeconds,
  setPaused,
  setQuery,
  setView,
  snapshot$,
  toggleCharts,
  resetFixture,
} from "./store";

const PANEL = "#232328";
const BASE = "#1c1c20";
const TEXT = "#d5d6e0";
const MUTED = "#7e7f8a";
const FAINT = "#595962";
const LINE = "#323236";
const AMBER = "#ca9437";
const ROSE = "#a9778f";
const SAGE = "#8da69f";
const MAUVE = "#a388a1";
const BLUE = "#8499c0";
const CORAL = "#b17173";

export default function App() {
  const fixture = useValue(snapshot$.fixture);
  const sampling = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => {
    if (snapshot$.fixture.peek()) {
      resetFixture();
    }
    let stopped = false;
    const tick = async () => {
      if (stopped || controls$.paused.peek() || snapshot$.fixture.peek()) {
        return;
      }
      try {
        accept(await sampleCollector());
      } catch (error) {
        snapshot$.unavailable.set(error instanceof Error ? error.message : "Collector failed");
      }
    };
    const schedule = () => {
      sampling.current = setTimeout(async () => {
        await tick();
        if (!stopped) {
          schedule();
        }
      }, controls$.interval.peek() * 1000);
    };
    schedule();
    const subscription = DeviceEventEmitter.addListener("monitor-command", (command: string) => {
      if (command === "pause") {
        setPaused(!controls$.paused.peek());
      } else if (command === "processes") {
        setApps(false);
      } else if (command === "apps") {
        setApps(true);
      } else if (command === "dismiss") {
        dismissDetail();
      }
    });
    return () => {
      stopped = true;
      if (sampling.current) {
        clearTimeout(sampling.current);
      }
      subscription.remove();
    };
  }, [fixture]);
  return (
    <View style={styles.root} accessibilityLabel={fixture ? "Monitor fixture" : "Monitor"}>
      <Toolbar />
      <ResourceStrip />
      <Headers />
      <ProcessList />
      <Footer />
      <DetailSheet />
    </View>
  );
}

function Toolbar() {
  const apps = useValue(controls$.apps);
  const paused = useValue(controls$.paused);
  const charts = useValue(controls$.showCharts);
  const interval = useValue(controls$.interval);
  const view = useValue(controls$.view);
  const query = useValue(controls$.query);
  return (
    <View style={styles.toolbar}>
      <Segment
        label="Processes"
        selected={!apps}
        accessibilityLabel="Show processes"
        onPress={() => setApps(false)}
      />
      <Segment
        label="Apps"
        selected={apps}
        accessibilityLabel="Show apps"
        onPress={() => setApps(true)}
      />
      <Segment
        label={paused ? "Resume" : "Pause"}
        selected={paused}
        accessibilityLabel={paused ? "Resume updates" : "Pause updates"}
        onPress={() => setPaused(!paused)}
      />
      <Segment
        label="Charts"
        selected={charts}
        accessibilityLabel="Toggle resource charts"
        onPress={toggleCharts}
      />
      {[0.5, 1, 2, 5].map((seconds) => (
        <Segment
          key={seconds}
          label={`${seconds}s`}
          selected={interval === seconds}
          accessibilityLabel={`Refresh every ${seconds} seconds`}
          onPress={() => setIntervalSeconds(seconds)}
        />
      ))}
      {(["all", "memory", "processes"] as const).map((mode) => (
        <Segment
          key={mode}
          label={mode[0].toUpperCase() + mode.slice(1)}
          selected={view === mode}
          accessibilityLabel={`View ${mode}`}
          onPress={() => setView(mode)}
        />
      ))}
      <TextInput
        value={query}
        onChangeText={setQuery}
        placeholder="Search"
        placeholderTextColor={FAINT}
        accessibilityLabel="Search"
        style={styles.search}
      />
    </View>
  );
}

function Segment({
  label,
  selected,
  accessibilityLabel,
  onPress,
}: {
  label: string;
  selected: boolean;
  accessibilityLabel: string;
  onPress: () => void;
}) {
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={accessibilityLabel}
      accessibilityState={{ selected }}
      onPress={onPress}
      style={[styles.segment, selected && styles.segmentOn]}
    >
      <Text style={styles.segmentText}>{label}</Text>
    </Pressable>
  );
}

function ResourceStrip() {
  const view = useValue(controls$.view);
  const charts = useValue(controls$.showCharts);
  const layout = layoutFor(view);
  if (!charts || view === "processes") {
    return null;
  }
  return (
    <View style={styles.strip} accessibilityLabel="resource-strip">
      {layout.cpu ? <CpuPanel /> : null}
      {layout.memory ? <MemoryPanel /> : null}
      {layout.disk ? <DiskPanel /> : null}
      {layout.network ? <NetworkPanel /> : null}
    </View>
  );
}

function CpuPanel() {
  const cpu = useValue(snapshot$.cpu);
  const values = useValue(histories$.system.cpu);
  return (
    <Panel label="CPU" value={`${Math.round(cpu)}%`} testID="panel-cpu">
      <Sparkline values={values} color={AMBER} max={100} height={36} width={180} />
    </Panel>
  );
}

function MemoryPanel() {
  const used = useValue(snapshot$.usedMemory);
  const total = useValue(snapshot$.totalMemory);
  const values = useValue(histories$.system.memory);
  return (
    <Panel label="Memory" value={bytes(used)} testID="panel-memory">
      <Sparkline values={values} color={ROSE} max={total || 1} height={28} width={180} />
    </Panel>
  );
}

function DiskPanel() {
  const read = useValue(snapshot$.diskReadPerSec);
  const write = useValue(snapshot$.diskWritePerSec);
  const reads = useValue(histories$.system.diskRead);
  const writes = useValue(histories$.system.diskWrite);
  return (
    <Panel label="Disk" value={rate(read + write)} testID="panel-disk">
      <Sparkline values={reads} color={SAGE} max={Math.max(...reads, 1)} height={16} width={180} />
      <Sparkline values={writes} color={MAUVE} max={Math.max(...writes, 1)} height={16} width={180} />
    </Panel>
  );
}

function NetworkPanel() {
  const rx = useValue(snapshot$.networkRxPerSec);
  const tx = useValue(snapshot$.networkTxPerSec);
  const receives = useValue(histories$.system.networkRx);
  const sends = useValue(histories$.system.networkTx);
  return (
    <Panel label="Network" value={rate(rx + tx)} testID="panel-network">
      <Sparkline values={receives} color={BLUE} max={Math.max(...receives, 1)} height={16} width={180} />
      <Sparkline values={sends} color={CORAL} max={Math.max(...sends, 1)} height={16} width={180} />
    </Panel>
  );
}

function Panel({
  label,
  value,
  testID,
  children,
}: {
  label: string;
  value: string;
  testID: string;
  children: React.ReactNode;
}) {
  return (
    <View style={styles.panel} accessibilityLabel={testID}>
      <View style={styles.panelHead}>
        <Text style={styles.muted}>{label}</Text>
        <Text style={styles.value}>{value}</Text>
      </View>
      {children}
    </View>
  );
}

function Headers() {
  const view = useValue(controls$.view);
  const apps = useValue(controls$.apps);
  const layout = layoutFor(view);
  return (
    <View style={styles.header}>
      <Header label={apps ? "App" : "Process"} sort="name" flex />
      {layout.cpuColumn ? <Header label="% CPU" sort="cpu" /> : null}
      {layout.memoryColumn ? <Header label="RAM" sort="memory" /> : null}
      {layout.threads ? <Header label="Thr" sort="threads" /> : null}
      {layout.pid ? <Header label={apps ? "Procs" : "PID"} sort="pid" /> : null}
      {layout.user ? <Text style={styles.headerCell}>User</Text> : null}
    </View>
  );
}

function Header({ label, sort, flex }: { label: string; sort: SortKey; flex?: boolean }) {
  const active = useValue(() => controls$.sort.get() === sort);
  const descending = useValue(controls$.descending);
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={`sort-${sort}`}
      onPress={() => chooseSort(sort)}
      style={flex ? styles.headerFlex : styles.headerCell}
    >
      <Text style={styles.muted}>
        {label}
        {active ? (descending ? " ↓" : " ↑") : ""}
      </Text>
    </Pressable>
  );
}

function ProcessList() {
  const keys = useValue(() => rows$.get().map((row) => row.key));
  const renderItem = useCallback(
    ({ item }: { item: string }) => <ProcessRow rowKey={item} />,
    [],
  );
  const keyExtractor = useCallback((item: string) => item, []);
  if (keys.length === 0) {
    return (
      <View style={styles.empty}>
        <Text accessibilityLabel="empty" style={styles.muted}>
          No matching processes
        </Text>
      </View>
    );
  }
  return (
    <LegendList
      data={keys}
      keyExtractor={keyExtractor}
      renderItem={renderItem}
      recycleItems
      estimatedItemSize={28}
      style={styles.list}
    />
  );
}

function ProcessRow({ rowKey }: { rowKey: string }) {
  const row = useValue(() => rows$.get().find((candidate) => candidate.key === rowKey));
  const selected = useValue(() => selectedKey(controls$.detail.get()) === rowKey);
  const view = useValue(controls$.view);
  const history = useValue(() =>
    row?.kind === "app" ? histories$.apps[row.name].get() : histories$.processes[rowKey].get(),
  );
  if (!row) {
    return null;
  }
  const layout = layoutFor(view);
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={`row-${row.pid}`}
      accessibilityValue={{ text: row.name }}
      onPress={() => selectRow(row)}
      style={[styles.row, selected && styles.rowSelected]}
    >
      <Text style={styles.name}>{row.name}</Text>
      {layout.cpuColumn ? (
        <Text accessibilityLabel={`cpu-${row.pid}`} style={styles.metric}>
          {cpuLabel(row.cpu)}
        </Text>
      ) : null}
      {layout.cpuColumn ? (
        <Sparkline values={history?.cpu ?? []} color={BLUE} max={100} height={12} width={45} />
      ) : null}
      {layout.memoryColumn ? <Text style={styles.metric}>{bytes(row.memory)}</Text> : null}
      {layout.threads ? <Text style={styles.metric}>{optional(row.threads)}</Text> : null}
      {layout.pid ? (
        <Text style={styles.metric}>{row.kind === "app" ? row.count : row.pid}</Text>
      ) : null}
      {layout.user ? <Text style={styles.metric}>{row.user}</Text> : null}
    </Pressable>
  );
}

function Footer() {
  const count = useValue(() => rows$.get().length);
  const apps = useValue(controls$.apps);
  const paused = useValue(controls$.paused);
  const cpu = useValue(snapshot$.cpu);
  const cores = useValue(snapshot$.cores);
  const uptime = useValue(snapshot$.uptime);
  const interval = useValue(controls$.interval);
  const fixture = useValue(snapshot$.fixture);
  const unavailable = useValue(snapshot$.unavailable);
  const status = [
    paused ? "Paused" : null,
    unavailable ? `Unavailable: ${unavailable}` : `System ${cpu.toFixed(1)}%`,
    `${cores} cores`,
    `up ${Math.floor(uptime / 3600)}h ${Math.floor(uptime / 60) % 60}m`,
    `${60 * interval}s window`,
    fixture ? "Fixture" : null,
  ]
    .filter(Boolean)
    .join(" · ");
  return (
    <View style={styles.footer}>
      <Text style={styles.muted}>
        {count} {apps ? "apps" : "processes"}
      </Text>
      <Text accessibilityLabel="status" style={styles.status}>
        {status}
      </Text>
    </View>
  );
}

function DetailSheet() {
  const detail = useValue(controls$.detail);
  const processes = useValue(snapshot$.processes);
  const rows = useValue(rows$);
  if (!detail) {
    return null;
  }
  if (detail.kind === "app") {
    const row = rows.find((candidate) => candidate.kind === "app" && candidate.name === detail.name);
    const members = processes.filter((process) => process.app === detail.name);
    return (
      <Sheet onClose={dismissDetail}>
        <Text accessibilityLabel="detail-name" style={styles.detailName}>
          {detail.name}
        </Text>
        <Text accessibilityLabel="detail-count">{row?.count ?? members.length} processes</Text>
        {members.map((member) => (
          <Pressable
            key={`${member.pid}:${member.startTime}`}
            accessibilityLabel={`detail-member-${member.pid}`}
            accessibilityValue={{ text: member.name }}
            onPress={() =>
              selectRow({
                key: `${member.pid}:${member.startTime}`,
                kind: "process",
                name: member.name,
                pid: member.pid,
                startTime: member.startTime,
                parent: member.parent,
                app: member.app,
                cpu: member.cpu,
                memory: member.memory,
                threads: member.threads,
                user: member.user,
                count: 1,
                memberKeys: [],
              })
            }
          >
            <Text style={styles.value}>{member.name}</Text>
          </Pressable>
        ))}
      </Sheet>
    );
  }
  const process = processes.find(
    (candidate) => candidate.pid === detail.pid && candidate.startTime === detail.startTime,
  );
  if (!process) {
    return null;
  }
  return (
    <Sheet onClose={dismissDetail}>
      <Text accessibilityLabel="detail-name" style={styles.detailName}>
        {process.name}
      </Text>
      <Field label="detail-pid" value={String(process.pid)} />
      <Field label="detail-parent" value={optional(process.parent)} />
      <Field label="detail-user" value={process.user} />
      <Field label="detail-threads" value={optional(process.threads)} />
      <Field label="detail-app" value={optional(process.app)} />
      <Field label="detail-cpu" value={`${cpuLabel(process.cpu)}%`} />
      <Field label="detail-memory" value={bytes(process.memory)} />
      <View accessibilityLabel="detail-cpu-history">
        <CpuHistory pid={process.pid} startTime={process.startTime} />
      </View>
    </Sheet>
  );
}

function CpuHistory({ pid, startTime }: { pid: number; startTime: number }) {
  const values = useValue(() => histories$.processes[`${pid}:${startTime}`].cpu.get() ?? []);
  return <Sparkline values={values} color={BLUE} max={100} height={28} width={160} />;
}

function Field({ label, value }: { label: string; value: string }) {
  return (
    <Text accessibilityLabel={label} style={styles.value}>
      {value}
    </Text>
  );
}

function Sheet({ children, onClose }: { children: React.ReactNode; onClose: () => void }) {
  return (
    <View style={styles.sheet} accessibilityLabel="detail">
      {children}
      <Pressable accessibilityLabel="Close details" onPress={onClose}>
        <Text style={styles.muted}>Close</Text>
      </Pressable>
    </View>
  );
}

function selectedKey(detail: { kind: string; pid?: number; startTime?: number; name?: string } | null) {
  if (!detail) {
    return null;
  }
  return detail.kind === "app" ? `app:${detail.name}` : `${detail.pid}:${detail.startTime}`;
}

const styles = StyleSheet.create({
  root: { flex: 1, backgroundColor: BASE } as ViewStyle,
  toolbar: {
    height: 38,
    backgroundColor: PANEL,
    borderBottomColor: LINE,
    borderBottomWidth: 1,
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
    paddingHorizontal: 8,
  },
  segment: {
    height: 22,
    paddingHorizontal: 8,
    borderRadius: 5,
    justifyContent: "center",
  },
  segmentOn: { backgroundColor: "#3e3e67" },
  segmentText: { color: TEXT, fontSize: 12 } as TextStyle,
  search: {
    width: 180,
    height: 26,
    color: TEXT,
    borderColor: LINE,
    borderWidth: 1,
    borderRadius: 5,
    paddingHorizontal: 8,
    marginLeft: "auto",
  },
  strip: {
    height: 82,
    backgroundColor: PANEL,
    borderBottomColor: LINE,
    borderBottomWidth: 1,
    flexDirection: "row",
  },
  panel: { flex: 1, paddingHorizontal: 12, paddingVertical: 6, gap: 4 },
  panelHead: { flexDirection: "row", justifyContent: "space-between" },
  header: {
    height: 26,
    backgroundColor: PANEL,
    flexDirection: "row",
    alignItems: "center",
    paddingRight: 8,
  },
  headerFlex: { flex: 1, paddingLeft: 12 },
  headerCell: { width: 72, textAlign: "right", color: MUTED, fontSize: 11 },
  list: { flex: 1 },
  empty: { flex: 1, alignItems: "center", justifyContent: "center" },
  row: {
    height: 28,
    flexDirection: "row",
    alignItems: "center",
    paddingHorizontal: 12,
    gap: 8,
  },
  rowSelected: { backgroundColor: "#3e3e67" },
  name: { flex: 1, color: TEXT, fontSize: 12 },
  metric: { width: 72, color: MUTED, fontSize: 11, textAlign: "right" },
  footer: {
    height: 30,
    backgroundColor: PANEL,
    borderTopColor: LINE,
    borderTopWidth: 1,
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    paddingHorizontal: 12,
  },
  status: { color: FAINT, fontSize: 11 },
  muted: { color: MUTED, fontSize: 11 },
  value: { color: TEXT, fontSize: 12 },
  sheet: {
    position: "absolute",
    right: 16,
    top: 96,
    width: 280,
    backgroundColor: PANEL,
    borderColor: LINE,
    borderWidth: 1,
    borderRadius: 8,
    padding: 12,
    gap: 6,
  },
  detailName: { color: TEXT, fontSize: 16 },
});

