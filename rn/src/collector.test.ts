import { translateSnapshot } from "./snapshot";

test("collector JSON keeps identity, units, and optional metadata", () => {
  const snapshot = translateSnapshot(
    {
      cpu: 12.5,
      used_memory: 1_000,
      total_memory: 2_000,
      disk_read_per_sec: 10,
      disk_write_per_sec: 20,
      network_rx_per_sec: 30,
      network_tx_per_sec: 40,
      uptime: 90,
      cores: 8,
      processes: [
        {
          pid: 4,
          parent: null,
          start_time: 77,
          name: "kernel_task",
          app: null,
          cpu: 1.5,
          memory: 200,
          threads: null,
          user: "root",
        },
      ],
    },
    500,
  );

  expect(snapshot.protocol).toBe(1);
  expect(snapshot.sampledAt).toBe(500);
  expect(snapshot.processes[0]).toEqual({
    pid: 4,
    parent: null,
    startTime: 77,
    name: "kernel_task",
    app: null,
    cpu: 1.5,
    memory: 200,
    threads: null,
    user: "root",
  });
});
