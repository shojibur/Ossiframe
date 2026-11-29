import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { logsApi, toIpcError, type JournalSince } from "@ossiframe/client";
import {
  AssistButton,
  Button,
  Checkbox,
  DisconnectedState,
  EmptyState,
  Input,
  Notice,
  Select,
  Toolbar,
  UnavailableState,
  cn,
  errorMessage,
  localTime,
} from "@ossiframe/ui";
import { loadLogs, tailLogs, useLogs, type LogEntry, type LogSource } from "./logs-store";

const SOURCES: { id: LogSource; label: string }[] = [
  { id: "journal", label: "Journal" },
  { id: "nginx-access", label: "NGINX access" },
  { id: "nginx-error", label: "NGINX error" },
  { id: "php-fpm", label: "PHP-FPM" },
  { id: "mysql-error", label: "MySQL error" },
];
const RANGES: { id: "" | JournalSince; label: string }[] = [
  { id: "", label: "Any time" },
  { id: "15m", label: "Last 15 minutes" },
  { id: "1h", label: "Last hour" },
  { id: "6h", label: "Last 6 hours" },
  { id: "24h", label: "Last 24 hours" },
  { id: "7d", label: "Last 7 days" },
];
const PRIORITIES: { id: string; label: string }[] = [
  { id: "", label: "Any priority" },
  { id: "0", label: "0 emergency and up" },
  { id: "1", label: "1 alert and up" },
  { id: "2", label: "2 critical and up" },
  { id: "3", label: "3 error and up" },
  { id: "4", label: "4 warning and up" },
  { id: "5", label: "5 notice and up" },
  { id: "6", label: "6 info and up" },
  { id: "7", label: "7 debug and up" },
];

const TAIL_INTERVAL_MS = 2000;
const UNIT_PATTERN = /^[A-Za-z0-9@._:-]{1,128}$/;
// Limits of the `logs` AI context (modules/ai-assistant/src/context.rs).
const AI_MAX_LINES = 500;
const AI_MAX_LINE_CHARS = 1000;
const AI_MAX_BYTES = 32 * 1024;

/** The newest lines that fit the AI context limits. */
function capForAi(lines: string[]): string[] {
  const enc = new TextEncoder();
  const out: string[] = [];
  let bytes = 0;
  for (let i = lines.length - 1; i >= 0 && out.length < AI_MAX_LINES; i--) {
    const l = (lines[i] ?? "").slice(0, AI_MAX_LINE_CHARS);
    const n = enc.encode(l).length;
    if (bytes + n > AI_MAX_BYTES) break;
    bytes += n;
    out.push(l);
  }
  return out.reverse();
}

function stamp(d: Date): string {
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}${p(d.getMonth() + 1)}${p(d.getDate())}-${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}`;
}

const Lines = memo(function Lines({ entries }: { entries: LogEntry[] }) {
  // Text nodes only: React escapes everything, and log text is never parsed as HTML.
  return (
    <>
      {entries.map((e) =>
        e.marker ? (
          <div key={e.id} className="my-1 border-y border-dashed border-border-strong bg-hover px-2 py-0.5 text-center font-sans text-label text-fg-muted italic">
            {e.text}
          </div>
        ) : (
          <div key={e.id}>{e.text}</div>
        ),
      )}
    </>
  );
});

function Labeled({ label, className, children }: { label: string; className?: string; children: React.ReactNode }) {
  return (
    <label className={cn("flex flex-col gap-0.5 text-label font-medium text-fg-muted", className)}>
      {label}
      {children}
    </label>
  );
}

export function LogsPage({ serverId, connected }: { serverId: string; connected: boolean }) {
  const state = useLogs(serverId);
  const [source, setSource] = useState<LogSource>(state.query?.source ?? "journal");
  const [unit, setUnit] = useState(state.query?.filters.unit ?? "");
  const [priority, setPriority] = useState(
    state.query?.filters.priority !== undefined ? String(state.query.filters.priority) : "",
  );
  const [since, setSince] = useState<"" | JournalSince>(state.query?.filters.since ?? "");
  const [grep, setGrep] = useState(state.query?.filters.grep ?? "");
  const [filter, setFilter] = useState("");
  const [tail, setTail] = useState(false);
  const [paused, setPaused] = useState(false);
  const [visible, setVisible] = useState(() => document.visibilityState === "visible");
  const [selected, setSelected] = useState("");
  const [note, setNote] = useState<string | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);
  const preRef = useRef<HTMLPreElement>(null);
  const stick = useRef(true);

  useEffect(() => {
    const on = () => setVisible(document.visibilityState === "visible");
    document.addEventListener("visibilitychange", on);
    return () => document.removeEventListener("visibilitychange", on);
  }, []);

  useEffect(() => {
    const on = () => {
      const sel = window.getSelection();
      const root = preRef.current;
      const inside =
        sel && !sel.isCollapsed && root && sel.anchorNode && sel.focusNode && root.contains(sel.anchorNode) && root.contains(sel.focusNode);
      setSelected(inside ? sel.toString() : "");
    };
    document.addEventListener("selectionchange", on);
    return () => document.removeEventListener("selectionchange", on);
  }, []);

  const loaded = state.query !== null && state.unavailable === null;
  // Not connected: the buffer is cleared by the stale hook, so tailing is off until Load.
  const tailing = tail && connected && loaded;
  const polling = tailing && !paused && visible;

  // Live tail: one poll at a time, every 2 s, only while mounted, visible, connected and not
  // paused. A skipped poll (`null`) is retried on the next tick.
  useEffect(() => {
    if (!polling) return;
    let stopped = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const loop = async () => {
      const keepGoing = await tailLogs(serverId);
      if (stopped) return;
      if (!keepGoing) {
        setTail(false);
        return;
      }
      timer = setTimeout(() => void loop(), TAIL_INTERVAL_MS);
    };
    timer = setTimeout(() => void loop(), TAIL_INTERVAL_MS);
    return () => {
      stopped = true;
      if (timer !== undefined) clearTimeout(timer);
    };
  }, [polling, serverId]);

  const needle = filter.trim().toLowerCase();
  const shown = useMemo(
    () => (needle ? state.entries.filter((e) => e.marker || e.text.toLowerCase().includes(needle)) : state.entries),
    [state.entries, needle],
  );
  const shownLines = useMemo(() => shown.filter((e) => !e.marker).map((e) => e.text), [shown]);

  useLayoutEffect(() => {
    const el = preRef.current;
    if (el && stick.current) el.scrollTop = el.scrollHeight;
  }, [shown]);

  const formError = useMemo(() => {
    if (source !== "journal") return null;
    if (unit.trim() && !UNIT_PATTERN.test(unit.trim())) return "Unit: use letters, digits and @ . _ : - only.";
    // eslint-disable-next-line no-control-regex
    if (grep.trim().length > 200 || /[\u0000-\u001f\u007f]/.test(grep)) return "Search: at most 200 characters, no control characters.";
    return null;
  }, [source, unit, grep]);

  function load() {
    setNote(null);
    setSaveError(null);
    setTail(false);
    setPaused(false);
    const t = unit.trim();
    const g = grep.trim();
    stick.current = true;
    void loadLogs(serverId, {
      source,
      filters:
        source === "journal"
          ? {
              ...(t ? { unit: t } : {}),
              ...(priority !== "" ? { priority: Number(priority) } : {}),
              ...(since ? { since } : {}),
              ...(g ? { grep: g } : {}),
            }
          : {},
    });
  }

  async function copy() {
    const text = selected || shownLines.join("\n");
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      setNote(selected ? "Copied the selection." : `Copied ${shownLines.length} lines.`);
    } catch {
      setNote("The clipboard is not available.");
    }
  }

  async function exportLines() {
    setSaveError(null);
    setNote(null);
    const text = shownLines.join("\n") + "\n";
    const name = `ossiframe-${state.query?.source ?? source}-${stamp(new Date())}.log`;
    try {
      if (await logsApi.save(name, text)) setNote("Saved.");
    } catch (e) {
      setSaveError(errorMessage(toIpcError(e)));
    }
  }

  const aiLines = useMemo(
    () => capForAi(selected ? selected.split("\n").filter((l) => l.trim() !== "") : shownLines),
    [selected, shownLines],
  );

  const lineCount = state.entries.filter((e) => !e.marker).length;
  return (
    <div className="flex flex-col gap-2">
      <div className="sticky top-0 z-10 -mx-1 flex flex-col gap-2 border-b border-border bg-surface px-1 pb-2">
        <Toolbar aria-label="Log source and filters" className="items-end">
          <Labeled label="Source" className="w-36">
            <Select value={source} onChange={(e) => setSource(e.target.value as LogSource)}>
              {SOURCES.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.label}
                </option>
              ))}
            </Select>
          </Labeled>
          {source === "journal" && (
            <>
              <Labeled label="Unit" className="w-32">
                <Input value={unit} placeholder="nginx" maxLength={128} onChange={(e) => setUnit(e.target.value)} />
              </Labeled>
              <Labeled label="Priority" className="w-44">
                <Select value={priority} onChange={(e) => setPriority(e.target.value)}>
                  {PRIORITIES.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.label}
                    </option>
                  ))}
                </Select>
              </Labeled>
              <Labeled label="Time range" className="w-40">
                <Select value={since} onChange={(e) => setSince(e.target.value as "" | JournalSince)}>
                  {RANGES.map((r) => (
                    <option key={r.id} value={r.id}>
                      {r.label}
                    </option>
                  ))}
                </Select>
              </Labeled>
              <Labeled label="Search" className="w-44">
                <Input value={grep} placeholder="text or pattern" maxLength={200} onChange={(e) => setGrep(e.target.value)} />
              </Labeled>
            </>
          )}
          <Button onClick={load} disabled={!connected || state.loading || formError !== null}>
            {state.loading ? "Loading…" : "Load"}
          </Button>
        </Toolbar>
        {formError && <p className="text-label text-danger">{formError}</p>}
        <Toolbar aria-label="Log view">
          <Checkbox
            checked={tailing}
            disabled={!connected || !loaded}
            onChange={(e) => setTail(e.target.checked)}
            label="Live tail"
          />
          {tailing && (
            <Button variant="secondary" size="sm" onClick={() => setPaused((p) => !p)}>
              {paused ? "Resume" : "Pause"}
            </Button>
          )}
          {tailing && (
            <span className="text-label text-fg-muted" role="status">
              {polling ? "Updating every 2 s" : paused ? "Paused" : visible ? "Waiting" : "Hidden: not updating"}
            </span>
          )}
          <div className="ml-auto flex items-center gap-2">
            <span className="w-48">
              <Input value={filter} placeholder="Filter loaded lines" aria-label="Filter loaded lines" onChange={(e) => setFilter(e.target.value)} />
            </span>
            <Button variant="secondary" size="sm" onMouseDown={(e) => e.preventDefault()} onClick={() => void copy()} disabled={shownLines.length === 0}>
              {selected ? "Copy selection" : "Copy"}
            </Button>
            <Button variant="secondary" size="sm" onClick={() => void exportLines()} disabled={shownLines.length === 0 || !connected}>
              Export
            </Button>
            {aiLines.length > 0 && state.query && (
              <AssistButton serverId={serverId} context={{ kind: "logs", source: state.query.source, lines: aiLines }} label="Log lines">
                Analyze with AI
              </AssistButton>
            )}
          </div>
        </Toolbar>
      </div>
      {state.error && <Notice tone="error">{state.error}</Notice>}
      {saveError && <Notice tone="error">{saveError}</Notice>}
      {!connected && state.entries.length > 0 && <Notice tone="warn">Not connected. These lines may be out of date.</Notice>}
      {note && (
        <p className="text-label text-fg-muted" role="status">
          {note}
        </p>
      )}
      {state.query && !state.unavailable && (
        <div className="text-label text-fg-muted tabular-nums">
          {shownLines.length} of {lineCount} lines shown
          {state.observedAt ? ` · read ${localTime(state.observedAt)}` : ""}
          {state.droppedOlder ? " · older lines dropped (the buffer keeps the newest 5,000)" : ""}
        </div>
      )}
      {state.unavailable ? (
        <UnavailableState
          title="Log not available"
          reason={
            <>
              <p>{state.unavailable.message}.</p>
              {state.unavailable.hint && <p className="text-label">{state.unavailable.hint}</p>}
            </>
          }
        />
      ) : !connected && state.entries.length === 0 ? (
        <DisconnectedState message="Connect to the server to read logs." />
      ) : !state.query ? (
        <EmptyState title="No log loaded" description="Choose a source and select Load." />
      ) : shown.length === 0 ? (
        <EmptyState title="No lines" description={needle ? "No loaded line matches the filter." : undefined} />
      ) : (
        <pre
          ref={preRef}
          onScroll={(e) => {
            const el = e.currentTarget;
            stick.current = el.scrollHeight - el.scrollTop - el.clientHeight < 24;
          }}
          tabIndex={0}
          className="h-[min(60vh,40rem)] min-h-64 overflow-auto rounded-md border border-border bg-sidebar px-2 py-1 font-mono text-[12px] leading-[1.35] [overflow-wrap:anywhere] whitespace-pre-wrap text-fg focus-visible:outline-2 focus-visible:outline-focus"
          aria-label="Log lines"
        >
          <Lines entries={shown} />
        </pre>
      )}
      <p className="text-label text-fg-muted">
        Logs can contain sensitive data. Lines are read with the SSH user's own permissions and shown as plain text.
      </p>
    </div>
  );
}
