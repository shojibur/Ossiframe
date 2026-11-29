import type { ReactNode } from "react";
import { cn } from "./cn";

export type BadgeTone = "neutral" | "accent" | "ok" | "warn" | "danger" | "info";

const tones: Record<BadgeTone, string> = {
  neutral: "border-border-strong",
  accent: "border-accent/60",
  ok: "border-ok/60",
  warn: "border-warn/60",
  danger: "border-danger/60",
  info: "border-info/60",
};

/** Small neutral label. Colour only tints the border; the text stays readable. */
export function Badge({ tone = "neutral", children, className }: { tone?: BadgeTone; children: ReactNode; className?: string }) {
  return (
    <span className={cn("inline-flex h-5 shrink-0 items-center whitespace-nowrap rounded-sm border px-1.5 text-label font-medium text-fg-muted", tones[tone], className)}>
      {children}
    </span>
  );
}

/** Keyboard shortcut hint. */
export function Kbd({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <kbd className={cn("inline-flex h-4.5 min-w-4.5 items-center justify-center rounded-sm border border-border-strong bg-hover px-1 font-sans text-[11px] leading-none text-fg-muted", className)}>
      {children}
    </kbd>
  );
}

/** Whether to show ⌘ or Ctrl in shortcut hints. */
export const isMac = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);
export const modKey = isMac ? "⌘" : "Ctrl";

/** `Kbd` hints for the platform's modifier plus a key, e.g. `<Shortcut keys="K" />`. */
export function Shortcut({ keys }: { keys: string }) {
  return (
    <span className="inline-flex items-center gap-0.5">
      <Kbd>{modKey}</Kbd>
      <Kbd>{keys}</Kbd>
    </span>
  );
}
