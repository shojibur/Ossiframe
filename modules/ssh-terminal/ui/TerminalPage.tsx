import { useEffect, useRef, useState, type KeyboardEvent as ReactKeyboardEvent, type ReactNode } from "react";
import { TERMINAL_LIMITS, type TerminalCloseReason } from "@ossiframe/client";
import {
  Button,
  Code,
  Dialog,
  DisconnectedState,
  EmptyState,
  IconButton,
  Kbd,
  cn,
  icons,
} from "@ossiframe/ui";
import { TerminalView } from "./TerminalView";
import {
  MAX_PASTE_CHARS,
  addTab,
  closeTab,
  copySelection,
  restartTab,
  runtime,
  useTerminalTabs,
  type TerminalTab,
} from "./terminal-store";

const PREVIEW_LINES = 12;
const PREVIEW_LINE_CHARS = 200;

function endedText(reason: TerminalCloseReason | null, exitCode: number | null): string {
  switch (reason) {
    case "exited":
      return exitCode === null ? "The shell exited." : `The shell exited with code ${exitCode}.`;
    case "disconnected":
      return "The connection to the server ended.";
    case "identityChanged":
      return "The server's host key or address changed, so the session was closed.";
    case "closedByUser":
      return "The session was closed.";
    default:
      return "The session failed.";
  }
}

function preview(text: string): { lines: string[]; count: number } {
  const all = text.split(/\r\n|\r|\n/);
  const lines = all.slice(0, PREVIEW_LINES).map((l) => (l.length > PREVIEW_LINE_CHARS ? `${l.slice(0, PREVIEW_LINE_CHARS)}…` : l));
  return { lines, count: all.length };
}

const { CircleAlert, Info, Plus, X } = icons;

/** Slim one-line banner under the tab strip. */
function Banner({ tone, children, action }: { tone: "info" | "warn"; children: ReactNode; action?: ReactNode }) {
  const Icon = tone === "warn" ? CircleAlert : Info;
  return (
    <div
      role={tone === "warn" ? "alert" : "status"}
      className={cn(
        "flex min-h-7 items-center gap-2 rounded-md border px-2.5 py-1 text-label text-fg",
        tone === "warn" ? "border-warn/50 bg-warn/10" : "border-border bg-sidebar",
      )}
    >
      <Icon aria-hidden size={14} className={cn("shrink-0", tone === "warn" ? "text-warn" : "text-info")} />
      <span className="min-w-0 flex-1">{children}</span>
      {action}
    </div>
  );
}

/** Small dot that says what state the session is in, with a text alternative. */
function SessionDot({ status, reason }: { status: TerminalTab["status"]; reason: TerminalCloseReason | null }) {
  const [color, text] =
    status === "open"
      ? ["bg-ok", "Connected"]
      : status === "closed"
        ? [reason === "exited" || reason === "closedByUser" ? "bg-fg-faint" : "bg-warn", "Ended"]
        : ["bg-info animate-pulse", "Starting"];
  return (
    <span role="img" aria-label={text} title={text} className={cn("size-2 shrink-0 rounded-full", color)} />
  );
}

function sessionText(t: TerminalTab): string {
  if (t.status === "open") return t.user ? `${t.user} · connected` : "connected";
  if (t.status === "closed") return "session ended";
  return "starting…";
}

/** The Terminal tab of Deploy and of generated apps that opt in. */
export function TerminalPage({ serverId, connected }: { serverId: string; connected: boolean }) {
  const tabs = useTerminalTabs(serverId);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [full, setFull] = useState(false);
  const [pending, setPending] = useState<{ tabId: string; text: string } | null>(null);
  const [note, setNote] = useState<string | null>(null);

  const active: TerminalTab | undefined = tabs.find((t) => t.id === activeId) ?? tabs[tabs.length - 1];

  // Esc leaves full screen when the focus is outside the terminal. Inside it Esc belongs to the
  // shell (vim and others), so Shift+Esc is used there.
  useEffect(() => {
    if (!full) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || pending) return;
      const inTerminal = e.target instanceof Element && e.target.closest(".xterm") !== null;
      if (!inTerminal || e.shiftKey) setFull(false);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [full, pending]);

  const open = () => {
    const id = addTab(serverId);
    if (id) setActiveId(id);
    else setNote(`At most ${TERMINAL_LIMITS.maxPerServer} terminals per server.`);
  };

  const requestPaste = (tabId: string, text: string) => {
    setNote(null);
    if (text.length > MAX_PASTE_CHARS) {
      setNote(`That paste is too large (over ${MAX_PASTE_CHARS.toLocaleString()} characters), so nothing was sent.`);
    } else if (/[\r\n]/.test(text)) {
      setPending({ tabId, text });
    } else {
      runtime(tabId)?.term.paste(text);
    }
  };

  const pasteFromClipboard = async () => {
    if (!active) return;
    try {
      const text = await navigator.clipboard.readText();
      if (text) requestPaste(active.id, text);
    } catch {
      setNote("The clipboard could not be read. Use Cmd/Ctrl+V in the terminal instead.");
    }
  };

  const confirmPaste = () => {
    if (pending) {
      const rt = runtime(pending.tabId);
      rt?.term.paste(pending.text);
      rt?.term.focus();
    }
    setPending(null);
  };

  const closeActive = (t: TerminalTab) => {
    closeTab(serverId, t.id);
    if (activeId === t.id) setActiveId(null);
  };

  const tabRefs = useRef<Record<string, HTMLButtonElement | null>>({});
  const onTabsKey = (e: ReactKeyboardEvent) => {
    if (tabs.length === 0) return;
    const i = Math.max(0, tabs.findIndex((t) => t.id === active?.id));
    let next = -1;
    if (e.key === "ArrowRight") next = (i + 1) % tabs.length;
    else if (e.key === "ArrowLeft") next = (i - 1 + tabs.length) % tabs.length;
    else if (e.key === "Home") next = 0;
    else if (e.key === "End") next = tabs.length - 1;
    const t = tabs[next];
    if (!t) return;
    e.preventDefault();
    setActiveId(t.id);
    tabRefs.current[t.id]?.focus();
  };
  const p = pending ? preview(pending.text) : null;
  const showStrip = tabs.length > 0 || connected;
  return (
    <div className={cn("flex flex-col gap-2", full && "fixed inset-0 z-30 bg-surface p-3")}>
      {!connected && tabs.length === 0 && <DisconnectedState message="Connect to this server to open a terminal." />}
      {showStrip && (
        <div className="flex flex-wrap items-center gap-2 border-b border-border">
          <div role="tablist" aria-label="Terminals" onKeyDown={onTabsKey} className="flex min-w-0 flex-wrap items-center gap-1">
            {tabs.map((t) => {
              const selected = t.id === active?.id;
              return (
                <div
                  key={t.id}
                  className={cn(
                    "-mb-px flex items-center border-b-2",
                    selected ? "border-accent text-fg" : "border-transparent text-fg-muted hover:text-fg",
                  )}
                >
                  <button
                    ref={(el) => {
                      tabRefs.current[t.id] = el;
                    }}
                    type="button"
                    role="tab"
                    aria-selected={selected}
                    tabIndex={selected ? 0 : -1}
                    className="h-8 rounded-sm px-2 text-body focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-focus"
                    onClick={() => setActiveId(t.id)}
                  >
                    {t.title}
                    {t.status === "closed" ? " (ended)" : ""}
                  </button>
                  <IconButton size="sm" label={`Close ${t.title}`} icon={<X size={14} />} onClick={() => closeActive(t)} />
                </div>
              );
            })}
            <Button
              size="sm"
              variant="ghost"
              onClick={open}
              disabled={!connected || tabs.length >= TERMINAL_LIMITS.maxPerServer}
            >
              <Plus aria-hidden size={14} />
              New terminal
            </Button>
          </div>
        </div>
      )}
      {tabs.length === 0 && connected && (
        <EmptyState
          title="No terminal open"
          description="A terminal gives you a shell on this server over the existing SSH connection."
          action={<Button onClick={open}>Open terminal</Button>}
        />
      )}
      {note && <Banner tone="warn">{note}</Banner>}
      {active?.status === "open" && active.operationActive && (
        <Banner tone="warn">An Ossiframe operation is running or needs review on this server. Commands you type here can interfere with it.</Banner>
      )}
      {active?.status === "closed" && (
        <Banner
          tone={active.reason === "exited" || active.reason === "closedByUser" ? "info" : "warn"}
          action={
            connected ? (
              <Button size="sm" onClick={() => restartTab(active.id)}>
                New session
              </Button>
            ) : undefined
          }
        >
          Session ended. {active.error ?? endedText(active.reason, active.exitCode)}
        </Banner>
      )}
      {active && (
        <div className={cn("flex min-h-0 flex-col overflow-hidden rounded-lg border border-border-strong shadow-sm", full && "flex-1")}>
          <div className="flex h-10 shrink-0 items-center gap-2 border-b border-border bg-sidebar px-3">
            <SessionDot status={active.status} reason={active.reason} />
            <span className="min-w-0 truncate text-body font-medium text-fg">{active.title}</span>
            <span className="min-w-0 truncate font-mono text-label text-fg-muted">{sessionText(active)}</span>
            <div className="ml-auto flex shrink-0 items-center gap-1">
              <Button size="sm" variant="ghost" disabled={!active} onClick={() => active && copySelection(active.id)}>
                <icons.Copy aria-hidden size={14} />
                Copy
              </Button>
              <Button size="sm" variant="ghost" disabled={active.status !== "open"} onClick={() => void pasteFromClipboard()}>
                <icons.ClipboardPaste aria-hidden size={14} />
                Paste
              </Button>
              <Button
                size="sm"
                variant="ghost"
                onClick={() => setFull((f) => !f)}
                title={full ? "Esc outside the terminal, or Shift+Esc inside it" : "Full screen"}
              >
                {full ? <icons.Minimize2 aria-hidden size={14} /> : <icons.Maximize2 aria-hidden size={14} />}
                {full ? "Exit full screen" : "Full screen"}
              </Button>
            </div>
          </div>
          {active.status === "open" && active.user !== null && (
            <p role="status" className="flex items-center gap-2 border-b border-border bg-info/8 px-3 py-1.5 text-label text-fg">
              <Info aria-hidden size={14} className="shrink-0 text-info" />
              Commands you type run directly on the server as {active.user}. Ossiframe does not review them.
            </p>
          )}
          <div data-terminal className={cn("min-h-0 bg-[#fbfbfd] p-3 dark:bg-[#0c0c0f]", full ? "flex-1" : "h-[480px]")}>
            <TerminalView key={active.id} tabId={active.id} onPaste={requestPaste} onExitFullscreen={() => setFull(false)} />
          </div>
        </div>
      )}
      {full && (
        <p className="text-label text-fg-muted">
          <Kbd>Esc</Kbd> outside the terminal or <Kbd>Shift</Kbd> <Kbd>Esc</Kbd> inside it leaves full screen.
        </p>
      )}
      <Dialog
        open={pending !== null}
        onOpenChange={(o) => !o && setPending(null)}
        title="Paste multiple lines?"
        description="Pasted lines run as soon as they reach the shell. Check them first."
        footer={
          <>
            <Button variant="secondary" onClick={() => setPending(null)}>
              Cancel
            </Button>
            <Button onClick={confirmPaste}>Paste</Button>
          </>
        }
      >
        {p && pending && (
          <div className="flex flex-col gap-1">
            <p className="text-label text-fg-muted">
              {p.count} lines, {pending.text.length.toLocaleString()} characters
              {p.count > PREVIEW_LINES ? `. The first ${PREVIEW_LINES} lines are shown.` : "."}
            </p>
            <Code maxHeight={256}>{p.lines.join("\n")}</Code>
          </div>
        )}
      </Dialog>
    </div>
  );
}
