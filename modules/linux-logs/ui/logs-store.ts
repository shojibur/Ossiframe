// Per-server log buffer. Module level, so it survives the page remounting when the user
// switches tab. Held in memory only and cleared when the connection goes stale or the server
// is removed. Log text is never persisted.
import { useSyncExternalStore } from "react";
import {
  logsApi,
  toIpcError,
  type JournalArgs,
  type JournalResult,
  type LogFileArgs,
  type LogFileResult,
  type LogFileSource,
  type LogPosition,
} from "@ossiframe/client";
import { errorMessage } from "@ossiframe/ui";

export type LogSource = "journal" | LogFileSource;

/** Most entries (lines and markers) kept per server. The oldest are dropped. */
export const MAX_BUFFER = 5000;

export type JournalFilters = Omit<JournalArgs, "lines" | "cursor">;

export interface LogQuery {
  source: LogSource;
  filters: JournalFilters;
}

export interface LogEntry {
  id: number;
  /** A marker is a notice inserted between lines, not a log line. */
  marker: boolean;
  text: string;
}

export interface LogsState {
  entries: LogEntry[];
  /** The buffer limit was reached and older entries were dropped. */
  droppedOlder: boolean;
  /** What the buffer holds; live tail repeats this query. */
  query: LogQuery | null;
  cursor: string | null;
  position: LogPosition | null;
  loading: boolean;
  error: string | null;
  unavailable: { message: string; hint: string | null } | null;
  observedAt: string | null;
}

const EMPTY: LogsState = {
  entries: [],
  droppedOlder: false,
  query: null,
  cursor: null,
  position: null,
  loading: false,
  error: null,
  unavailable: null,
  observedAt: null,
};

const LOAD_LINES = 500;
const TAIL_LINES = 1000;

let states: ReadonlyMap<string, LogsState> = new Map();
const generations = new Map<string, number>();
const polling = new Set<string>();
const listeners = new Set<() => void>();
let nextId = 1;

function emit() {
  listeners.forEach((l) => l());
}
function set(id: string, patch: Partial<LogsState>) {
  const next = new Map(states);
  next.set(id, { ...(states.get(id) ?? EMPTY), ...patch });
  states = next;
  emit();
}
function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}
function generation(id: string) {
  return generations.get(id) ?? 0;
}

/** Current buffer for a server. Re-renders the component when it changes. */
export function useLogs(serverId: string): LogsState {
  return useSyncExternalStore(subscribe, () => states.get(serverId) ?? EMPTY);
}

/** Forget everything about a server (disconnect, stale, removed). Late results are discarded. */
export function clearLogs(serverId: string) {
  generations.set(serverId, generation(serverId) + 1);
  const next = new Map(states);
  next.delete(serverId);
  states = next;
  emit();
}

function entry(text: string, marker = false): LogEntry {
  return { id: nextId++, marker, text };
}

function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}

interface Flags {
  truncated: boolean;
  gap?: boolean;
  rotated?: boolean;
  skippedBytes?: number;
}

/** Marker lines for what the backend reported, placed before the new lines. */
function markers(f: Flags): LogEntry[] {
  const out: LogEntry[] = [];
  if (f.gap) out.push(entry("— journal position lost (rotated or vacuumed); entries in between may be missing —", true));
  if (f.rotated) out.push(entry("— log rotated; some entries may be missing —", true));
  if (f.skippedBytes) out.push(entry(`— ${formatBytes(f.skippedBytes)} skipped —`, true));
  if (f.truncated) out.push(entry("— some lines were cut or older lines were left out —", true));
  return out;
}

function limit(entries: LogEntry[], already: boolean): { entries: LogEntry[]; droppedOlder: boolean } {
  if (entries.length <= MAX_BUFFER) return { entries, droppedOlder: already };
  return { entries: entries.slice(entries.length - MAX_BUFFER), droppedOlder: true };
}

type Result = (JournalResult | LogFileResult) & { cursor?: string | null; position?: LogPosition | null };

function journalArgs(q: LogQuery, lines: number, cursor?: string): JournalArgs {
  const a: JournalArgs = { lines };
  const f = q.filters;
  if (f.unit) a.unit = f.unit;
  if (f.priority !== undefined) a.priority = f.priority;
  if (f.since) a.since = f.since;
  if (f.grep) a.grep = f.grep;
  if (cursor) a.cursor = cursor;
  return a;
}

function fileArgs(q: LogQuery, lines?: number, position?: LogPosition): LogFileArgs {
  const a: LogFileArgs = { source: q.source as LogFileSource };
  if (lines !== undefined) a.lines = lines;
  if (position) a.position = position;
  return a;
}

function toFlags(r: Result): Flags {
  return {
    truncated: r.truncated,
    ...("gap" in r ? { gap: r.gap } : {}),
    ...("rotated" in r ? { rotated: r.rotated, skippedBytes: r.skippedBytes } : {}),
  };
}

/** The user's explicit "Load": replaces the buffer. Waits for other work on the server. */
export async function loadLogs(serverId: string, query: LogQuery) {
  const gen = generation(serverId);
  set(serverId, { loading: true, error: null });
  try {
    const r: Result =
      query.source === "journal"
        ? await logsApi.journal(serverId, journalArgs(query, LOAD_LINES))
        : await logsApi.file(serverId, fileArgs(query, LOAD_LINES));
    if (gen !== generation(serverId)) return;
    if (!r.available) {
      set(serverId, {
        loading: false,
        entries: [],
        droppedOlder: false,
        query,
        cursor: null,
        position: null,
        unavailable: { message: r.message ?? "not available", hint: r.hint },
        observedAt: r.observedAt,
      });
      return;
    }
    const lim = limit([...markers({ truncated: r.truncated }), ...r.lines.map((l) => entry(l))], false);
    set(serverId, {
      ...lim,
      loading: false,
      query,
      cursor: r.cursor ?? null,
      position: r.position ?? null,
      unavailable: null,
      observedAt: r.observedAt,
    });
  } catch (e) {
    if (gen !== generation(serverId)) return;
    const err = toIpcError(e);
    set(serverId, { loading: false, error: errorMessage(err) });
  }
}

/**
 * One live-tail poll with the query of the last load. Resolves `true` when the buffer was
 * updated or the poll was skipped (try again on the next tick), and `false` when tailing
 * should stop (error or the log became unavailable).
 */
export async function tailLogs(serverId: string): Promise<boolean> {
  const cur = states.get(serverId);
  const q = cur?.query;
  if (!cur || !q || cur.unavailable) return false;
  if (polling.has(serverId)) return true;
  polling.add(serverId);
  const gen = generation(serverId);
  try {
    const r: Result | null =
      q.source === "journal"
        ? await logsApi.pollJournal(serverId, journalArgs(q, TAIL_LINES, cur.cursor ?? undefined))
        : await logsApi.pollFile(serverId, fileArgs(q, undefined, cur.position ?? undefined));
    if (gen !== generation(serverId)) return false;
    if (r === null) return true;
    if (!r.available) {
      set(serverId, { unavailable: { message: r.message ?? "not available", hint: r.hint } });
      return false;
    }
    const fresh = [...markers(toFlags(r)), ...r.lines.map((l) => entry(l))];
    // A journal read without a cursor repeats the last lines, so it replaces the buffer.
    const replace = q.source === "journal" && cur.cursor === null;
    const base = replace ? [] : (states.get(serverId)?.entries ?? []);
    if (fresh.length === 0 && !replace) {
      set(serverId, { cursor: r.cursor ?? cur.cursor, position: r.position ?? cur.position, observedAt: r.observedAt });
      return true;
    }
    const lim = limit([...base, ...fresh], replace ? false : (states.get(serverId)?.droppedOlder ?? false));
    set(serverId, {
      ...lim,
      cursor: r.cursor ?? (replace ? null : cur.cursor),
      position: r.position ?? cur.position,
      observedAt: r.observedAt,
    });
    return true;
  } catch (e) {
    if (gen === generation(serverId)) {
      const err = toIpcError(e);
      set(serverId, { error: errorMessage(err) });
    }
    return false;
  } finally {
    polling.delete(serverId);
  }
}
