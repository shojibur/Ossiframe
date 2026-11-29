import {
  CircleAlert,
  CircleCheck,
  CircleX,
  Info,
  Loader,
  Minus,
} from "lucide-react";
import type { ReactNode } from "react";
import { cn } from "./cn";

export type Tone = "ok" | "warn" | "error" | "neutral" | "busy";
export type StatusTone = Tone | "info";

const icons = {
  ok: [CircleCheck, "text-ok"],
  warn: [CircleAlert, "text-warn"],
  error: [CircleX, "text-danger"],
  info: [Info, "text-info"],
  neutral: [Minus, "text-fg-faint"],
  busy: [Loader, "text-info animate-spin"],
} as const;

/** Status is always an icon plus a text label, never color alone. */
export function Status({
  tone,
  children,
  className,
}: {
  tone: StatusTone;
  children: ReactNode;
  className?: string;
}) {
  const [Icon, color] = icons[tone];
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1.5 align-middle text-label text-fg",
        className,
      )}
    >
      <Icon aria-hidden size={14} className={cn("shrink-0", color)} />
      {children}
    </span>
  );
}

/** Existing name for `Status`. Same look. */
export function StatusBadge({
  tone,
  children,
}: {
  tone: Tone;
  children: ReactNode;
}) {
  return <Status tone={tone}>{children}</Status>;
}

export function Notice({
  tone,
  children,
}: {
  tone: "error" | "warn" | "info";
  children: ReactNode;
}) {
  const style = {
    error: "border-danger/50 bg-danger/10",
    warn: "border-warn/50 bg-warn/10",
    info: "border-border-strong bg-hover",
  }[tone];
  const [Icon, color] = icons[tone];
  return (
    <div
      role={tone === "error" ? "alert" : "status"}
      className={cn(
        "flex items-start gap-2 rounded-md border px-3 py-2 text-body text-fg",
        style,
      )}
    >
      <Icon aria-hidden size={14} className={cn("mt-0.5 shrink-0", color)} />
      <div className="min-w-0">{children}</div>
    </div>
  );
}

/** Two-column key/value list. Values render as text only. */
export function KeyValue({ rows }: { rows: [string, ReactNode][] }) {
  return (
    <dl className="grid grid-cols-[minmax(120px,max-content)_1fr] gap-x-6 gap-y-1.5 text-body">
      {rows.map(([k, v]) => (
        <div key={k} className="contents">
          <dt className="text-fg-muted">{k}</dt>
          <dd className="break-words text-fg">{v}</dd>
        </div>
      ))}
    </dl>
  );
}

/** Monospace text for fingerprints, hosts and paths. */
export function Mono({
  children,
  className,
}: {
  children: ReactNode;
  className?: string;
}) {
  return (
    <code
      className={cn("font-mono text-label break-all select-all", className)}
    >
      {children}
    </code>
  );
}
