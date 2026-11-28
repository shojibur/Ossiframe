import { useEffect, useState } from "react";
import { TERMINAL_LIMITS, type TerminalCloseReason } from "@ossiframe/client";
import { Button, Dialog, Notice, cn } from "@ossiframe/ui";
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

  const p = pending ? preview(pending.text) : null;

  return (
    <div className={cn("flex flex-col gap-3", full && "fixed inset-0 z-30 gap-2 bg-white p-3 dark:bg-slate-950")}>
      {!connected && tabs.length === 0 && <Notice tone="info">Connect to this server to open a terminal.</Notice>}

      {(tabs.length > 0 || connected) && (
        <div className="flex flex-wrap items-center gap-2">
          <div role="tablist" className="flex flex-wrap items-center gap-1">
            {tabs.map((t) => (
              <div
                key={t.id}
                className={cn(
                  "flex items-center rounded-md border text-sm",
                  t.id === active?.id
                    ? "border-slate-400 bg-slate-100 dark:border-slate-600 dark:bg-slate-800"
                    : "border-slate-200 dark:border-slate-800",
                )}
              >
                <button
                  type="button"
                  role="tab"
                  aria-selected={t.id === active?.id}
                  className="px-2.5 py-1"
                  onClick={() => setActiveId(t.id)}
                >
                  {t.title}
                  {t.status === "closed" ? " (ended)" : ""}
                </button>
                <button
                  type="button"
                  aria-label={`Close ${t.title}`}
                  title="Close"
                  className="px-1.5 py-1 text-slate-500 hover:text-slate-900 dark:hover:text-slate-100"
                  onClick={() => closeActive(t)}
                >
                  ×
                </button>
              </div>
            ))}
            <Button
              size="sm"
              variant="secondary"
              onClick={open}
              disabled={!connected || tabs.length >= TERMINAL_LIMITS.maxPerServer}
            >
              New terminal
            </Button>
          </div>
          <div className="ml-auto flex items-center gap-1">
            <Button size="sm" variant="ghost" disabled={!active} onClick={() => active && copySelection(active.id)}>
              Copy
            </Button>
            <Button size="sm" variant="ghost" disabled={!active || active.status !== "open"} onClick={() => void pasteFromClipboard()}>
              Paste
            </Button>
            <Button
              size="sm"
              variant="ghost"
              disabled={!active}
              onClick={() => setFull((f) => !f)}
              title={full ? "Esc outside the terminal, or Shift+Esc inside it" : "Full screen"}
            >
              {full ? "Exit full screen" : "Full screen"}
            </Button>
          </div>
        </div>
      )}

      {tabs.length === 0 && connected && (
        <div className="flex flex-col items-start gap-2">
          <p className="text-sm text-slate-600 dark:text-slate-400">
            A terminal gives you a shell on this server over the existing SSH connection.
          </p>
          <Button onClick={open}>Open terminal</Button>
        </div>
      )}

      {note && <Notice tone="warn">{note}</Notice>}

      {active?.status === "open" && active.user !== null && (
        <Notice tone="info">
          Commands you type run directly on the server as {active.user}. Ossiframe does not review them.
        </Notice>
      )}
      {active?.status === "open" && active.operationActive && (
        <Notice tone="warn">
          An Ossiframe operation is running or needs review on this server. Commands you type here can interfere with it.
        </Notice>
      )}
      {active?.status === "closed" && (
        <Notice tone={active.reason === "exited" || active.reason === "closedByUser" ? "info" : "warn"}>
          <div className="flex flex-wrap items-center gap-3">
            <span>{active.error ?? endedText(active.reason, active.exitCode)}</span>
            {connected && (
              <Button size="sm" onClick={() => restartTab(active.id)}>
                New session
              </Button>
            )}
          </div>
        </Notice>
      )}

      {active && (
        <div
          className={cn(
            "min-h-0 rounded-md bg-[#0b1120] p-2",
            full ? "flex-1" : "h-[480px]",
          )}
        >
          <TerminalView key={active.id} tabId={active.id} onPaste={requestPaste} onExitFullscreen={() => setFull(false)} />
        </div>
      )}

      <Dialog
        open={pending !== null}
        onOpenChange={(o) => !o && setPending(null)}
        title="Paste multiple lines?"
        description="Pasted lines run as soon as they reach the shell. Check them first."
        className="z-50"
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
            <p className="text-xs text-slate-500">
              {p.count} lines, {pending.text.length.toLocaleString()} characters
              {p.count > PREVIEW_LINES ? `. The first ${PREVIEW_LINES} lines are shown.` : "."}
            </p>
            <pre className="max-h-64 overflow-auto rounded-md bg-slate-100 p-2 font-mono text-xs break-all whitespace-pre-wrap dark:bg-slate-800">
              {p.lines.join("\n")}
            </pre>
          </div>
        )}
      </Dialog>
    </div>
  );
}
