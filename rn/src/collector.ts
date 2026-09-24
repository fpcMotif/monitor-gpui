import { NativeModules } from "react-native";
import { translateSnapshot, type RawSnapshot } from "./snapshot";

export async function sampleCollector() {
  const json = await NativeModules.CollectorModule.sample();
  const raw = JSON.parse(json) as RawSnapshot;
  if (!Array.isArray(raw.processes)) {
    throw new Error("Collector snapshot has no process list");
  }
  return translateSnapshot(raw);
}
