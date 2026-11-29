// Terminal tabs per server. The xterm instances live here, outside React, so switching to another
// tab of the app keeps the scrollback. Backend sessions are closed by `closeServer` (stale or removed).
//
// Terminal data goes only from the session channel to xterm and from xterm to `terminalApi.write`.
// It is never logged, stored or passed anywhere else. No xterm clipboard or link addon is loaded, so
// the remote side cannot read or write the clipboard (no OSC 52).
import { useSyncExternalStore } from "react";
import { Terminal, type ITheme } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { terminalApi, TERMINAL_LIMITS, type TerminalCloseReason, type TerminalMessage } from "@ossiframe/client";

export const SCROLLBACK = 5000;
const RESIZE_DEBOUNCE_MS = 120;
/** Characters per `terminal_write`. 16,000 UTF-16 units are at most 48 KB of UTF-8, under the 64 KiB limit. */
const WRITE_CHUNK = 16_000;
/** Largest paste accepted. */
export const MAX_PASTE_CHARS = 1_000_000;

export type TabStatus = "new" | "opening" | "open" | "closed";

/** What React renders. Replaced, never mutated. */
export interface TerminalTab {
  id: string;
  title: string;
  status: TabStatus;
  user: string | null;
  operationActive: boolean;
  reason: TerminalCloseReason | null;
  exitCode: number | null;
  /** Set when opening failed. Plain text from the backend, no terminal data. */
  error: string | null;
}

export interface Runtime {
  serverId: string;
  term: Terminal;
  fit: FitAddon;
  decoder: TextDecoder;
  /** Output bytes xterm has written but the backend has not been told about yet. */
  ackPending: number;
  /** `term.write` calls whose callback has not run yet. */
  writing: number;
  sessionId: string | null;
  /** Bumped per session so late messages of an earlier session are ignored. */
  generation: number;
  queue: Promise<void>;
  /** The xterm root element, moved between containers as the page mounts and unmounts. */
  el: HTMLElement | null;
  resizeTimer: number | undefined;
  disposed: boolean;
}

/**
 * xterm colours for the current theme. Full 16-colour palettes tuned for a light and a dark
 * background, so `ls`, `git` and prompts stay readable; the cursor uses the accent token. The theme
 * is read at runtime from `data-theme`, so both modes work.
 */
export function terminalTheme(): ITheme {
  const root = document.documentElement;
  const dark = root.getAttribute("data-theme") === "dark";
  const css = getComputedStyle(root);
  const v = (name: string, fallback: string) => css.getPropertyValue(name).trim() || fallback;
  if (dark) {
    return {
      background: "#0c0c0f",
      foreground: "#e4e4ea",
      cursor: v("--accent", "#8b93f2"),
      cursorAccent: "#0c0c0f",
      selectionBackground: "#33355a",
      black: "#3b3b44",
      red: "#f26d6a",
      green: "#5fd068",
      yellow: "#e2b340",
      blue: "#6ea8fe",
      magenta: "#c49bff",
      cyan: "#4dd0e1",
      white: "#d4d4dc",
      brightBlack: "#6c6c78",
      brightRed: "#ff8a86",
      brightGreen: "#7ee787",
      brightYellow: "#f2cc60",
      brightBlue: "#8cbcff",
      brightMagenta: "#d6b4ff",
      brightCyan: "#7be0ee",
      brightWhite: "#ffffff",
    };
  }
  return {
    background: "#fbfbfd",
    foreground: "#1f1f26",
    cursor: v("--accent", "#4f5bd5"),
    cursorAccent: "#fbfbfd",
    selectionBackground: "#cfd3f7",
    black: "#3a3a44",
    red: "#c62828",
    green: "#1a7f37",
    yellow: "#8a5a00",
    blue: "#0b63ce",
    magenta: "#7b3fb8",
    cyan: "#0f7b8a",
    white: "#8a8a96",
    brightBlack: "#6c6c78",
    brightRed: "#d93636",
    brightGreen: "#238636",
    brightYellow: "#9a6700",
    brightBlue: "#1f6fe0",
    brightMagenta: "#8e4ccf",
    brightCyan: "#157f93",
    brightWhite: "#2c2c34",
  };
}
let themeObserver: MutationObserver | null = null;
/** One observer for all terminals: re-applies the theme when `data-theme` on <html> changes. */
function watchTheme(): void {
  if (themeObserver || typeof MutationObserver === "undefined") return;
  themeObserver = new MutationObserver(() => {
    const theme = terminalTheme();
    for (const rt of runtimes.values()) if (!rt.disposed) rt.term.options.theme = theme;
  });
  themeObserver.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
}
const EMPTY: TerminalTab[] = [];
const tabs = new Map<string, TerminalTab[]>();
const runtimes = new Map<string, Runtime>();
const counters = new Map<string, number>();
const listeners = new Set<() => void>();
let seq = 0;

function emit(): void {
  for (const l of listeners) l();
}

function setTabs(serverId: string, next: TerminalTab[]): void {
  if (next.length === 0) tabs.delete(serverId);
  else tabs.set(serverId, next);
  emit();
}

function patch(serverId: string, id: string, p: Partial<TerminalTab>): void {
  const cur = tabs.get(serverId);
  if (!cur) return;
  setTabs(serverId, cur.map((t) => (t.id === id ? { ...t, ...p } : t)));
}

export function useTerminalTabs(serverId: string): TerminalTab[] {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => tabs.get(serverId) ?? EMPTY,
  );
}

export function runtime(tabId: string): Runtime | undefined {
  return runtimes.get(tabId);
}

function fromBase64(b64: string): Uint8Array {
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

/** Splits text into pieces below the write limit without cutting a surrogate pair. */
export function chunkText(text: string, size = WRITE_CHUNK): string[] {
  const out: string[] = [];
  let i = 0;
  while (i < text.length) {
    let end = Math.min(i + size, text.length);
    const last = text.charCodeAt(end - 1);
    if (end < text.length && last >= 0xd800 && last <= 0xdbff) end -= 1;
    out.push(text.slice(i, end));
    i = end;
  }
  return out;
}

function sendInput(rt: Runtime, data: string): void {
  const sid = rt.sessionId;
  if (!sid) return;
  // One write at a time, in order. A failure means the session is gone; the closed message tells the user.
  rt.queue = rt.queue.then(async () => {
    for (const piece of chunkText(data)) {
      if (rt.disposed || rt.sessionId !== sid) return;
      try {
        await terminalApi.write(sid, piece);
      } catch {
        return;
      }
    }
  });
}

function queueResize(rt: Runtime, cols: number, rows: number): void {
  window.clearTimeout(rt.resizeTimer);
  rt.resizeTimer = window.setTimeout(() => {
    const sid = rt.sessionId;
    if (!sid || rt.disposed) return;
    const c = Math.min(Math.max(cols, 1), TERMINAL_LIMITS.maxCols);
    const r = Math.min(Math.max(rows, 1), TERMINAL_LIMITS.maxRows);
    void terminalApi.resize(sid, c, r).catch(() => undefined);
  }, RESIZE_DEBOUNCE_MS);
}

/** Adds a tab. Its session starts when the view has mounted and measured the terminal (`startSession`). */
export function addTab(serverId: string): string | null {
  const cur = tabs.get(serverId) ?? EMPTY;
  if (cur.length >= TERMINAL_LIMITS.maxPerServer) return null;
  const id = `t${++seq}`;
  const n = (counters.get(serverId) ?? 0) + 1;
  counters.set(serverId, n);
  const term = new Terminal({
    scrollback: SCROLLBACK,
    cursorBlink: true,
    fontFamily: 'ui-monospace, SFMono-Regular, Menlo, Consolas, "Liberation Mono", monospace',
    fontSize: 13,
    lineHeight: 1.25,
    cursorStyle: "bar",
    cursorWidth: 2,
    allowProposedApi: false,
    theme: terminalTheme(),
  });
  watchTheme();
  const fit = new FitAddon();
  term.loadAddon(fit);
  const rt: Runtime = {
    serverId,
    term,
    fit,
    decoder: new TextDecoder("utf-8"),
    ackPending: 0,
    writing: 0,
    sessionId: null,
    generation: 0,
    queue: Promise.resolve(),
    el: null,
    resizeTimer: undefined,
    disposed: false,
  };
  term.onData((d) => sendInput(rt, d));
  term.onResize(({ cols, rows }) => queueResize(rt, cols, rows));
  runtimes.set(id, rt);
  setTabs(serverId, [
    ...cur,
    { id, title: `Terminal ${n}`, status: "new", user: null, operationActive: false, reason: null, exitCode: null, error: null },
  ]);
  return id;
}

/** Acknowledgement batch size; well below the backend's 256 KiB window. */
const ACK_BATCH = 32 * 1024;

/** Tells the backend how much output xterm has written. */
function flushAck(rt: Runtime): void {
  const sid = rt.sessionId;
  if (!sid || rt.ackPending === 0) return;
  const bytes = rt.ackPending;
  rt.ackPending = 0;
  void terminalApi.ack(sid, bytes).catch(() => undefined);
}

/** Starts the session of a tab that has not started yet. Safe to call more than once. */
export function ensureStarted(tabId: string): void {
  const rt = runtimes.get(tabId);
  const tab = rt && tabs.get(rt.serverId)?.find((t) => t.id === tabId);
  if (tab?.status === "new") void startSession(tabId);
}

/** Copies the user's selection. Called only from the user's copy action. */
export function copySelection(tabId: string): void {
  const text = runtimes.get(tabId)?.term.getSelection() ?? "";
  if (text) void navigator.clipboard.writeText(text).catch(() => undefined);
}

/** Opens a backend session for a tab that has not started or has ended. */
export async function startSession(tabId: string): Promise<void> {
  const rt = runtimes.get(tabId);
  if (!rt || rt.disposed) return;
  const gen = ++rt.generation;
  rt.decoder = new TextDecoder("utf-8");
  rt.ackPending = 0;
  rt.writing = 0;
  rt.sessionId = null;
  patch(rt.serverId, tabId, { status: "opening", reason: null, exitCode: null, error: null, user: null });
  const live = () => !rt.disposed && rt.generation === gen;
  const onMessage = (m: TerminalMessage) => {
    if (!live()) return;
    if (m.kind === "opened") {
      patch(rt.serverId, tabId, { status: "open", user: m.user, operationActive: m.operationActive });
    } else if (m.kind === "data") {
      const bytes = fromBase64(m.data);
      rt.writing += 1;
      // Flow control: the backend sends at most 256 KiB that xterm has not
      // finished writing. Acknowledge from xterm's write callback.
      rt.term.write(rt.decoder.decode(bytes, { stream: true }), () => {
        if (!live()) return;
        rt.writing -= 1;
        rt.ackPending += bytes.length;
        if (rt.ackPending >= ACK_BATCH || rt.writing === 0) flushAck(rt);
      });
    } else {
      rt.sessionId = null;
      patch(rt.serverId, tabId, { status: "closed", reason: m.reason, exitCode: m.exitCode });
    }
  };
  try {
    const sid = await terminalApi.open(rt.serverId, rt.term.cols, rt.term.rows, onMessage);
    if (!live()) {
      void terminalApi.close(sid).catch(() => undefined);
      return;
    }
    // The closed message can arrive before this resolves; then there is no session to keep.
    const cur = tabs.get(rt.serverId)?.find((t) => t.id === tabId);
    if (cur && cur.status !== "closed") {
      rt.sessionId = sid;
      // Output can arrive before the id is known; acknowledge it now.
      flushAck(rt);
    }
  } catch (e) {
    if (!live()) return;
    const kind = typeof e === "object" && e !== null && "kind" in e ? String((e as { kind: unknown }).kind) : "internal";
    patch(rt.serverId, tabId, { status: "closed", reason: "error", error: openError(kind, e) });
  }
}

function openError(kind: string, e: unknown): string {
  if (kind === "validation") {
    const m = (e as { message?: unknown }).message;
    return typeof m === "string" ? m : "The terminal limits were reached.";
  }
  if (kind === "notConnected") return "The server is not connected.";
  if (kind === "connectionLost") return "The connection to the server was lost.";
  return "The server did not open a shell.";
}

/** Starts a new session in a tab whose session ended. The old output stays in the scrollback. */
export function restartTab(tabId: string): void {
  const rt = runtimes.get(tabId);
  if (!rt) return;
  rt.term.reset();
  void startSession(tabId);
}

function dispose(tabId: string): void {
  const rt = runtimes.get(tabId);
  if (!rt) return;
  rt.disposed = true;
  window.clearTimeout(rt.resizeTimer);
  const sid = rt.sessionId;
  rt.sessionId = null;
  if (sid) void terminalApi.close(sid).catch(() => undefined);
  rt.term.dispose();
  rt.el = null;
  runtimes.delete(tabId);
}

export function closeTab(serverId: string, tabId: string): void {
  dispose(tabId);
  setTabs(serverId, (tabs.get(serverId) ?? EMPTY).filter((t) => t.id !== tabId));
}

/** Closes all of a server's sessions and drops its tabs. Used when the connection data is stale or the server is removed. */
export function closeServer(serverId: string): void {
  for (const t of tabs.get(serverId) ?? EMPTY) dispose(t.id);
  counters.delete(serverId);
  setTabs(serverId, []);
}
