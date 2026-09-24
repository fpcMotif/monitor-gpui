export function bytes(value: number): string {
  if (value >= 1_000_000_000) {
    return `${(value / 1_000_000_000).toFixed(2)} GB`;
  }
  return `${(value / 1_000_000).toFixed(1)} MB`;
}

export function rate(value: number): string {
  if (value >= 1_000_000) {
    return `${(value / 1_000_000).toFixed(1)} MB/s`;
  }
  return `${(value / 1_000).toFixed(0)} KB/s`;
}

export function cpuLabel(value: number): string {
  return value.toFixed(1);
}

export function optional(value: number | string | null | undefined): string {
  if (value == null || value === "") {
    return "—";
  }
  return String(value);
}
