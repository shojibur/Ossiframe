// Per-server monitoring state. Module level, so history survives the page
// remounting (tab or server switch). Memory only; cleared by the lifecycle hooks.
import { useSyncExternalStore } from "react";
import {
  makeEntry,
  pushEntry,
  snapshotOf,
  topProcesses,
  type Entry,
  type Filesystem,
  type ProcRow,
  type ProcSnapshot,
  type RawProcesses,
  type RawSample,
} from "./metrics";

export const INTERVALS = [2, 5, 10, 30] as const;
export type IntervalSec = (typeof INTERVALS)[number];

export interface ServerState {
  entries: Entry[];
  filesystems: Filesystem[];
  limitations: string[];
  observedAt: string | null;
  /** Consecutive polls skipped because other work on the server goes first. */
  skipped: number;
  error: string | null;
  intervalSec: IntervalSec;
  paused: boolean;
  processes: ProcRow[] | null;
  processesNote: string | null;
}
const initial = (): ServerState => ({
  entries: [],
  filesystems: [],
  limitations: [],
  observedAt: null,
  skipped: 0,
  error: null,
  intervalSec: 5,
  paused: false,
  processes: null,
  processesNote: null,
});
const EMPTY: ServerState = initial();

let states: ReadonlyMap<string, ServerState> = new Map();
// Not rendered: the baselines for the next delta, and a generation counter so a
// reply that arrives after a clear (disconnect) is dropped.
const prevSample = new Map<string, RawSample>();
const prevProcs = new Map<string, ProcSnapshot>();
const generations = new Map<string, number>();
const listeners = new Set<() => void>();

function set(id: string, patch: Partial<ServerState>) {
  const next = new Map(states);
  next.set(id, { ...(states.get(id) ?? initial()), ...patch });
  states = next;
  listeners.forEach((l) => l());
}
function subscribe(l: () => void) {
  listeners.add(l);
  return () => {
    listeners.delete(l);
  };
}

export function useMonitoring(serverId: string): ServerState {
  return useSyncExternalStore(subscribe, () => states.get(serverId) ?? EMPTY);
}
export function generation(serverId: string): number {
  return generations.get(serverId) ?? 0;
}
export const getState = (serverId: string): ServerState => states.get(serverId) ?? EMPTY;

export function setInterval_(serverId: string, intervalSec: IntervalSec) {
  set(serverId, { intervalSec });
}
export function setPaused(serverId: string, paused: boolean) {
  set(serverId, { paused });
}
export function setError(serverId: string, gen: number, error: string | null) {
  if (gen === generation(serverId)) set(serverId, { error });
}
/** A poll resolved `null`: skipped for priority. Nothing is recorded. */
export function recordSkipped(serverId: string, gen: number) {
  if (gen === generation(serverId)) set(serverId, { skipped: getState(serverId).skipped + 1, error: null });
}
export function recordSample(serverId: string, gen: number, raw: RawSample) {
  if (gen !== generation(serverId)) return;
  const cur = getState(serverId);
  const entry = makeEntry(prevSample.get(serverId) ?? null, raw, cur.intervalSec);
  prevSample.set(serverId, raw);
  set(serverId, {
    entries: pushEntry(cur.entries, entry),
    filesystems: raw.filesystems,
    limitations: raw.limitations,
    observedAt: raw.observedAt,
    skipped: 0,
    error: null,
  });
}
export function recordProcesses(serverId: string, gen: number, raw: RawProcesses) {
  if (gen !== generation(serverId)) return;
  const cur = getState(serverId);
  const snap = snapshotOf(raw, Date.now());
  const rows = topProcesses(prevProcs.get(serverId) ?? null, snap, raw.processes, cur.intervalSec);
  prevProcs.set(serverId, snap);
  const notes = [];
  if (raw.truncated) notes.push("Only the first 500 processes were read.");
  if (raw.skipped > 0) notes.push(`${raw.skipped} line(s) could not be read.`);
  set(serverId, { processes: rows, processesNote: notes.join(" ") || null });
}
/** Forget the process baseline, e.g. when the panel closes (its next snapshot has no CPU %). */
export function resetProcesses(serverId: string) {
  prevProcs.delete(serverId);
  if (states.has(serverId)) set(serverId, { processes: null, processesNote: null });
}

/** Drops history and baselines (disconnect, connect, removal). Keeps interval and pause. */
export function clearServer(serverId: string) {
  generations.set(serverId, generation(serverId) + 1);
  prevSample.delete(serverId);
  prevProcs.delete(serverId);
  const old = states.get(serverId);
  const next = new Map(states);
  next.set(serverId, { ...initial(), intervalSec: old?.intervalSec ?? 5, paused: old?.paused ?? false });
  states = next;
  listeners.forEach((l) => l());
}
/** Profile removed: forget everything including settings. */
export function removeServer(serverId: string) {
  clearServer(serverId);
  const next = new Map(states);
  next.delete(serverId);
  states = next;
  listeners.forEach((l) => l());
}
