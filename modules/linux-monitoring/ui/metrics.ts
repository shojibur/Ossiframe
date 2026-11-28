// Pure rate maths for the Monitoring page. No React, no I/O.
//
// The backend returns raw counters. Rates are deltas between two consecutive
// samples divided by the SERVER's uptime difference, never the local clock.
// Wherever a rate cannot be trusted the result is `null`, which the charts draw
// as a gap: a missing baseline, a reboot (uptime went down), a counter that
// went down (reset or wrap), a non-positive time step, or a step larger than
// `MAX_GAP_FACTOR` poll intervals (samples were skipped).

export const MAX_GAP_FACTOR = 3;
export const HISTORY_LIMIT = 300;
/** Processes are polled every third tick, so a valid step may be up to 3 intervals long. */
export const PROCESS_EVERY_N_TICKS = 3;
/** Start-time estimates come from two clocks and 1 s resolution `etimes`. */
const START_TOLERANCE_MS = 5000;
export const TOP_PROCESSES = 15;

// ---- Shapes returned by the Rust operations (camelCase) -------------------

export interface CpuJiffies {
  user: number;
  nice: number;
  system: number;
  idle: number;
  iowait: number;
  irq: number;
  softirq: number;
  steal: number;
}
export interface DiskCounters {
  name: string;
  sectorsRead: number;
  sectorsWritten: number;
}
export interface NetCounters {
  name: string;
  rxBytes: number;
  txBytes: number;
}
export interface Filesystem {
  source: string;
  mount: string;
  totalBytes: number;
  usedBytes: number;
  availableBytes: number;
}
export interface RawSample {
  observedAt: string;
  cpu: CpuJiffies;
  memory: { totalKb: number; availableKb: number; swapTotalKb: number; swapFreeKb: number };
  load: { one: number; five: number; fifteen: number };
  uptimeSeconds: number;
  disks: DiskCounters[];
  interfaces: NetCounters[];
  filesystems: Filesystem[];
  limitations: string[];
}
export interface RawProcess {
  pid: number;
  user: string;
  etimes: number;
  times: number;
  rssKb: number;
  comm: string;
}
export interface RawProcesses {
  observedAt: string;
  processes: RawProcess[];
  truncated: boolean;
  skipped: number;
}

// ---- Derived values -------------------------------------------------------

export interface DeviceRate {
  name: string;
  /** Read or receive bytes per second; null when not computable. */
  a: number | null;
  /** Write or transmit bytes per second; null when not computable. */
  b: number | null;
}
/** One point of history. Rate fields are null where there is a gap. */
export interface Entry {
  /** Server uptime seconds when sampled. */
  uptime: number;
  memUsedKb: number;
  memTotalKb: number;
  swapUsedKb: number;
  swapTotalKb: number;
  load: [number, number, number];
  cpu: number | null;
  diskRead: number | null;
  diskWrite: number | null;
  netRx: number | null;
  netTx: number | null;
  disks: DeviceRate[];
  interfaces: DeviceRate[];
}

const sumJiffies = (c: CpuJiffies) => c.user + c.nice + c.system + c.idle + c.iowait + c.irq + c.softirq + c.steal;
const busyJiffies = (c: CpuJiffies) => sumJiffies(c) - c.idle - c.iowait;
const cpuKeys = ["user", "nice", "system", "idle", "iowait", "irq", "softirq", "steal"] as const;

function cpuPercent(prev: CpuJiffies, cur: CpuJiffies): number | null {
  if (cpuKeys.some((k) => cur[k] < prev[k])) return null;
  const total = sumJiffies(cur) - sumJiffies(prev);
  if (total <= 0) return null;
  const busy = busyJiffies(cur) - busyJiffies(prev);
  return Math.min(100, Math.max(0, (busy / total) * 100));
}

/** Per device rates. A device missing from `prev`, or whose counter went down, gets nulls. */
function deviceRates<T extends { name: string }>(
  prev: T[],
  cur: T[],
  read: (d: T) => [number, number],
  scale: number,
  dt: number,
): { list: DeviceRate[]; totalA: number | null; totalB: number | null } {
  const before = new Map(prev.map((d) => [d.name, d]));
  const list: DeviceRate[] = [];
  let totalA = 0;
  let totalB = 0;
  let anyReset = false;
  for (const d of cur) {
    const p = before.get(d.name);
    if (!p) {
      list.push({ name: d.name, a: null, b: null });
      continue; // new device: no baseline, left out of the total
    }
    const [a0, b0] = read(p);
    const [a1, b1] = read(d);
    if (a1 < a0 || b1 < b0) {
      anyReset = true;
      list.push({ name: d.name, a: null, b: null });
      continue;
    }
    const a = ((a1 - a0) * scale) / dt;
    const b = ((b1 - b0) * scale) / dt;
    list.push({ name: d.name, a, b });
    totalA += a;
    totalB += b;
  }
  // No device to sum, or any reset: the total is a gap, not a misleading 0.
  const ok = !anyReset && list.some((d) => d.a !== null);
  return { list, totalA: ok ? totalA : null, totalB: ok ? totalB : null };
}

/** Builds the history entry for `cur`. `prev` is the previous sample, if any. */
export function makeEntry(prev: RawSample | null, cur: RawSample, intervalSec: number): Entry {
  const m = cur.memory;
  const base: Entry = {
    uptime: cur.uptimeSeconds,
    memUsedKb: Math.max(0, m.totalKb - m.availableKb),
    memTotalKb: m.totalKb,
    swapUsedKb: Math.max(0, m.swapTotalKb - m.swapFreeKb),
    swapTotalKb: m.swapTotalKb,
    load: [cur.load.one, cur.load.five, cur.load.fifteen],
    cpu: null,
    diskRead: null,
    diskWrite: null,
    netRx: null,
    netTx: null,
    disks: cur.disks.map((d) => ({ name: d.name, a: null, b: null })),
    interfaces: cur.interfaces.map((d) => ({ name: d.name, a: null, b: null })),
  };
  if (!prev) return base;
  const dt = cur.uptimeSeconds - prev.uptimeSeconds; // negative after a reboot
  if (!(dt > 0) || dt > MAX_GAP_FACTOR * intervalSec) return base;
  const disks = deviceRates(prev.disks, cur.disks, (d) => [d.sectorsRead, d.sectorsWritten], 512, dt);
  const nets = deviceRates(prev.interfaces, cur.interfaces, (d) => [d.rxBytes, d.txBytes], 1, dt);
  return {
    ...base,
    cpu: cpuPercent(prev.cpu, cur.cpu),
    diskRead: disks.totalA,
    diskWrite: disks.totalB,
    netRx: nets.totalA,
    netTx: nets.totalB,
    disks: disks.list,
    interfaces: nets.list,
  };
}

/** Appends and keeps only the newest `HISTORY_LIMIT` entries. */
export function pushEntry(history: readonly Entry[], e: Entry): Entry[] {
  const next = [...history, e];
  return next.length > HISTORY_LIMIT ? next.slice(next.length - HISTORY_LIMIT) : next;
}

// ---- Processes ------------------------------------------------------------
//
// PID reuse: a process is identified by (pid, start), where
// start = observedAt - etimes (milliseconds, local clock). A pid whose start
// moved by more than START_TOLERANCE_MS is a different process: it is treated
// as new and has no CPU % until the next snapshot.

export interface ProcSnapshot {
  atMs: number;
  /** pid -> process with its estimated start (ms). */
  byPid: Map<number, { startMs: number; times: number }>;
}
export interface ProcRow {
  pid: number;
  user: string;
  comm: string;
  rssKb: number;
  /** Approximate CPU %, null for the first sample of a process or a gap. */
  cpu: number | null;
}

export function snapshotOf(p: RawProcesses, nowMs: number): ProcSnapshot {
  const parsed = Date.parse(p.observedAt);
  const atMs = Number.isNaN(parsed) ? nowMs : parsed;
  const byPid = new Map<number, { startMs: number; times: number }>();
  for (const r of p.processes) byPid.set(r.pid, { startMs: atMs - r.etimes * 1000, times: r.times });
  return { atMs, byPid };
}

/**
 * Approximate CPU % of every process: delta of cumulative CPU seconds (whole
 * seconds, so coarse) over the elapsed local time. Sorted by CPU, then by
 * resident memory, and cut to `TOP_PROCESSES`.
 */
export function topProcesses(
  prev: ProcSnapshot | null,
  cur: ProcSnapshot,
  rows: RawProcess[],
  intervalSec: number,
): ProcRow[] {
  const dtSec = prev ? (cur.atMs - prev.atMs) / 1000 : 0;
  const stepOk = prev !== null && dtSec > 0 && dtSec <= MAX_GAP_FACTOR * PROCESS_EVERY_N_TICKS * intervalSec;
  const out: ProcRow[] = rows.map((r) => {
    let cpu: number | null = null;
    const now = cur.byPid.get(r.pid);
    const before = prev?.byPid.get(r.pid);
    if (stepOk && now && before && Math.abs(now.startMs - before.startMs) <= START_TOLERANCE_MS && now.times >= before.times) {
      cpu = Math.max(0, ((now.times - before.times) / dtSec) * 100);
    }
    return { pid: r.pid, user: r.user, comm: r.comm, rssKb: r.rssKb, cpu };
  });
  out.sort((a, b) => (b.cpu ?? -1) - (a.cpu ?? -1) || b.rssKb - a.rssKb);
  return out.slice(0, TOP_PROCESSES);
}

// ---- Formatting -----------------------------------------------------------

export function formatBytes(n: number): string {
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  let v = n;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v.toFixed(i === 0 || v >= 100 ? 0 : 1)} ${units[i]}`;
}
export const formatRate = (n: number) => `${formatBytes(n)}/s`;
export const formatPercent = (n: number) => `${n.toFixed(n >= 10 ? 0 : 1)}%`;
