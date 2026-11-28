import { useEffect, useRef } from "react";
import "@xterm/xterm/css/xterm.css";
import { copySelection, ensureStarted, runtime } from "./terminal-store";

const IS_MAC = typeof navigator !== "undefined" && /Mac/i.test(navigator.platform);

interface Props {
  tabId: string;
  /** The user pasted text (Cmd/Ctrl+V or the context menu). The page decides whether to confirm it. */
  onPaste: (tabId: string, text: string) => void;
  /** Shift+Esc inside the terminal. Plain Esc is sent to the server. */
  onExitFullscreen: () => void;
}

/**
 * Mounts one tab's xterm instance. Clipboard access happens only here and only for the user's own
 * copy and paste: copy on Cmd/Ctrl+C with a selection, paste on the browser's paste event.
 * Remote output never touches the clipboard.
 */
export function TerminalView({ tabId, onPaste, onExitFullscreen }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const pasteRef = useRef(onPaste);
  const exitRef = useRef(onExitFullscreen);
  useEffect(() => {
    pasteRef.current = onPaste;
    exitRef.current = onExitFullscreen;
  });

  useEffect(() => {
    const rt = runtime(tabId);
    const el = host.current;
    if (!rt || !el) return;
    if (rt.el) el.appendChild(rt.el);
    else {
      rt.term.open(el);
      rt.el = rt.term.element ?? null;
    }
    const fit = () => {
      try {
        rt.fit.fit();
      } catch {
        // Not laid out yet; the next resize fits it.
      }
    };
    fit();

    rt.term.attachCustomKeyEventHandler((ev) => {
      if (ev.type !== "keydown") return true;
      const mod = IS_MAC ? ev.metaKey : ev.ctrlKey;
      const key = ev.key.toLowerCase();
      if (ev.key === "Escape" && ev.shiftKey) {
        exitRef.current();
        return false;
      }
      if (mod && key === "c" && (rt.term.hasSelection() || (!IS_MAC && ev.shiftKey))) {
        copySelection(tabId);
        return false;
      }
      // The browser then fires a paste event, handled below.
      if (mod && key === "v") return false;
      return true;
    });

    const onPasteEvent = (e: ClipboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      const text = e.clipboardData?.getData("text/plain") ?? "";
      if (text) pasteRef.current(tabId, text);
    };
    // Capture phase, so xterm's own paste handler never sees it.
    el.addEventListener("paste", onPasteEvent, true);

    let timer: number | undefined;
    const ro = new ResizeObserver(() => {
      window.clearTimeout(timer);
      timer = window.setTimeout(fit, 100);
    });
    ro.observe(el);
    const raf = requestAnimationFrame(() => {
      fit();
      ensureStarted(tabId);
      rt.term.focus();
    });
    return () => {
      cancelAnimationFrame(raf);
      window.clearTimeout(timer);
      ro.disconnect();
      el.removeEventListener("paste", onPasteEvent, true);
    };
  }, [tabId]);

  return <div ref={host} className="h-full min-h-0 w-full overflow-hidden" />;
}
