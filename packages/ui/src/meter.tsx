import type { ReactNode } from "react";
import { cn } from "./cn";
import { levelOf, type Level } from "./levels";

// Literal class names so Tailwind can see them.
const FILL: Record<Level, string> = { normal: "bg-accent", warn: "bg-warn", critical: "bg-danger" };

/** Horizontal usage bar. The value is always also shown as text next to it, never colour alone. */
export function Meter({
  value,
  label,
  warnAt,
  criticalAt,
  className,
}: {
  /** Percent 0 to 100. Null or not a number draws an empty track. */
  value: number | null | undefined;
  /** Accessible name, for example "Memory used". */
  label: string;
  warnAt?: number;
  criticalAt?: number;
  className?: string;
}) {
  const ok = value !== null && value !== undefined && Number.isFinite(value);
  const pct = ok ? Math.min(100, Math.max(0, value)) : 0;
  const level = levelOf(value, warnAt, criticalAt) ?? "normal";
  return (
    <div
      role="meter"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      {...(ok ? { "aria-valuenow": Math.round(pct) } : {})}
      className={cn("h-1.5 w-full overflow-hidden rounded-full bg-hover", className)}
    >
      <div className={cn("h-full rounded-full transition-[width]", FILL[level])} style={{ width: `${pct}%` }} />
    </div>
  );
}

export type ChipTone = "accent" | "ok" | "warn" | "danger" | "info";
const CHIP: Record<ChipTone, string> = {
  accent: "bg-accent/12 text-accent",
  ok: "bg-ok/12 text-ok",
  warn: "bg-warn/12 text-warn",
  danger: "bg-danger/12 text-danger",
  info: "bg-info/12 text-info",
};

/** Small rounded square with a tinted background that holds an icon. */
export function IconChip({ icon, tone = "accent", className }: { icon: ReactNode; tone?: ChipTone; className?: string }) {
  return (
    <span aria-hidden className={cn("inline-flex size-8 shrink-0 items-center justify-center rounded-lg", CHIP[tone], className)}>
      {icon}
    </span>
  );
}

/** Bordered block with an optional title row. Use for groups of related tiles or a chart. */
export function Panel({
  title,
  aside,
  children,
  className,
}: {
  title?: ReactNode;
  aside?: ReactNode;
  children: ReactNode;
  className?: string;
}) {
  return (
    <section className={cn("flex min-w-0 flex-col gap-3 rounded-lg border border-border bg-raised p-4", className)}>
      {(title || aside) && (
        <div className="flex min-h-5 items-center justify-between gap-3">
          {title && <h3 className="text-body font-semibold text-fg">{title}</h3>}
          {aside && <div className="flex items-center gap-2 text-label text-fg-muted">{aside}</div>}
        </div>
      )}
      {children}
    </section>
  );
}

/** Metric with an icon chip, a large value, a sub-line and an optional usage bar. */
export function StatTile({
  icon,
  tone = "accent",
  label,
  value,
  sub,
  percent,
  className,
}: {
  icon: ReactNode;
  tone?: ChipTone;
  label: ReactNode;
  value: ReactNode;
  sub?: ReactNode;
  /** Draws a usage bar under the value. */
  percent?: number | null | undefined;
  className?: string;
}) {
  const level = levelOf(percent);
  const chip: ChipTone = level === "critical" ? "danger" : level === "warn" ? "warn" : tone;
  return (
    <div className={cn("flex min-w-0 flex-col gap-2 rounded-lg border border-border bg-raised p-3.5", className)}>
      <div className="flex items-center gap-2.5">
        <IconChip icon={icon} tone={chip} />
        <div className="min-w-0 text-label text-fg-muted">{label}</div>
      </div>
      <div className="text-metric font-semibold text-fg tabular-nums">{value}</div>
      {percent !== undefined && <Meter value={percent} label={typeof label === "string" ? label : "Usage"} />}
      {sub && <div className="text-label text-fg-muted tabular-nums">{sub}</div>}
    </div>
  );
}
