import { PROTOCOL_VERSION, type ProcessSample, type Snapshot } from "./model";

export type RawProcess = {
  pid: number;
  parent: number | null;
  start_time: number;
  name: string;
  app: string | null;
  cpu: number;
  memory: number;
  threads: number | null;
  user: string;
};

export type RawSnapshot = {
  cpu: number;
  used_memory: number;
  total_memory: number;
  disk_read_per_sec: number;
  disk_write_per_sec: number;
  network_rx_per_sec: number;
  network_tx_per_sec: number;
  uptime: number;
  cores: number;
  processes: RawProcess[];
};

let sequence = 0;

export function translateSnapshot(raw: RawSnapshot, sampledAt = Date.now()): Snapshot {
  sequence += 1;
  return {
    protocol: PROTOCOL_VERSION,
    sequence,
    sampledAt,
    cpu: raw.cpu,
    usedMemory: raw.used_memory,
    totalMemory: raw.total_memory,
    diskReadPerSec: raw.disk_read_per_sec,
    diskWritePerSec: raw.disk_write_per_sec,
    networkRxPerSec: raw.network_rx_per_sec,
    networkTxPerSec: raw.network_tx_per_sec,
    uptime: raw.uptime,
    cores: raw.cores,
    processes: raw.processes.map(translateProcess),
  };
}

function translateProcess(process: RawProcess): ProcessSample {
  return {
    pid: process.pid,
    parent: process.parent,
    startTime: process.start_time,
    name: process.name,
    app: process.app,
    cpu: process.cpu,
    memory: process.memory,
    threads: process.threads,
    user: process.user,
  };
}
