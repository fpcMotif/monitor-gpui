export const DASH = "—";

export function bytes(value: number): string {
  return value >= 1_000_000_000 ? `${(value / 1_000_000_000).toFixed(2)} GB` : `${(value / 1_000_000).toFixed(1)} MB`;
}

export function rate(value: number): string {
  return value >= 1_000_000 ? `${(value / 1_000_000).toFixed(1)} MB/s` : `${(value / 1_000).toFixed(0)} KB/s`;
}

export function scaleMax(values: number[]): number {
  return Math.max(1, ...values) * 1.1;
}
