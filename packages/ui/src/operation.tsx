import { Ban, CircleAlert, CircleCheck, CircleDashed, CircleHelp, CircleX, Loader, SkipForward, type LucideIcon } from "lucide-react";
import { useRef, type KeyboardEvent, type ReactNode } from "react";
import { Button } from "./button";
import { cn } from "./cn";
import { DataTable } from "./data-table";
import { Dialog } from "./dialog";
import { Code } from "./layout";
import { Status, type StatusTone } from "./status";
import { focusRing } from "./styles";

/* ---------- OperationHeader ---------- */

/**
 * Header of an operation page. Presentational: callers format their own timestamps and duration.
 * Empty `created`, `started`, `finished` and `duration` are not shown.
 */
export function OperationHeader({
  title,
  state,
  stateTone,
  created,
  started,
  finished,
  duration,
  actions,
}: {
  /** Operation kind or name. */
  title: ReactNode;
  /** State label, for example "Running". */
  state: ReactNode;
  /** Tone of the `Status` (icon and colour). */
  stateTone: StatusTone;
  created?: ReactNode;
  started?: ReactNode;
  finished?: ReactNode;
  duration?: ReactNode;
  /** Buttons such as Cancel, Reconcile, Mark resolved, Roll back. */
  actions?: ReactNode;
}) {
  const times: [string, ReactNode][] = [
    ["Created", created],
    ["Started", started],
    ["Finished", finished],
    ["Duration", duration],
  ];
  return (
    <div className="flex flex-wrap items-start justify-between gap-3">
      <div className="flex min-w-0 flex-col gap-1">
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
          <h2 className="text-section font-semibold text-fg">{title}</h2>
          <Status tone={stateTone}>{state}</Status>
        </div>
        <dl className="flex flex-wrap gap-x-4 gap-y-0.5 text-label text-fg-muted">
          {times.map(([k, v]) =>
            v === undefined || v === null || v === "" ? null : (
              <div key={k} className="flex gap-1">
                <dt>{k}</dt>
                <dd className="text-fg tabular-nums">{v}</dd>
              </div>
            ),
          )}
        </dl>
      </div>
      {actions && <div className="flex shrink-0 flex-wrap items-center gap-1.5">{actions}</div>}
    </div>
  );
}

/* ---------- StepList ---------- */

export type StepStatus = "pending" | "running" | "succeeded" | "failed" | "skipped" | "cancelled" | "unknown";

const stepMeta: Record<StepStatus, { label: string; Icon: LucideIcon; color: string }> = {
  pending: { label: "Pending", Icon: CircleDashed, color: "text-fg-faint" },
  running: { label: "Running", Icon: Loader, color: "text-info animate-spin" },
  succeeded: { label: "Succeeded", Icon: CircleCheck, color: "text-ok" },
  failed: { label: "Failed", Icon: CircleX, color: "text-danger" },
  skipped: { label: "Skipped", Icon: SkipForward, color: "text-fg-faint" },
  cancelled: { label: "Cancelled", Icon: Ban, color: "text-warn" },
  unknown: { label: "Unknown outcome", Icon: CircleHelp, color: "text-warn" },
};

/** Status tone for a step status, for use with `Status` or `OperationHeader`. */
export function stepTone(status: StepStatus): StatusTone {
  switch (status) {
    case "succeeded":
      return "ok";
    case "failed":
      return "error";
    case "running":
      return "busy";
    case "cancelled":
    case "unknown":
      return "warn";
    default:
      return "neutral";
  }
}

export interface StepItem {
  id: string;
  title: ReactNode;
  status: StepStatus;
  exitCode?: number | null;
  /** Already formatted, for example "1.2 s". */
  duration?: ReactNode;
}

/**
 * Ordered list of steps. Up, Down, Home and End move focus; Enter or Space selects. Status is an
 * icon plus a text label. Place the selected step's output in `StepOutput`.
 */
export function StepList({
  steps,
  selectedId,
  onSelect,
  label = "Steps",
  empty = "No steps.",
}: {
  steps: StepItem[];
  selectedId?: string | null;
  onSelect?: (id: string) => void;
  label?: string;
  empty?: ReactNode;
}) {
  const ref = useRef<HTMLOListElement>(null);
  function onKeyDown(e: KeyboardEvent) {
    const items = Array.from(ref.current?.querySelectorAll<HTMLElement>("[data-step]") ?? []);
    const i = items.indexOf(document.activeElement as HTMLElement);
    let next = -1;
    if (e.key === "ArrowDown") next = i < 0 ? 0 : Math.min(items.length - 1, i + 1);
    else if (e.key === "ArrowUp") next = i < 0 ? items.length - 1 : Math.max(0, i - 1);
    else if (e.key === "Home") next = 0;
    else if (e.key === "End") next = items.length - 1;
    if (next < 0) return;
    e.preventDefault();
    items[next]?.focus();
  }
  if (steps.length === 0) return <p className="text-body text-fg-muted">{empty}</p>;
  return (
    <ol ref={ref} aria-label={label} onKeyDown={onKeyDown} className="flex flex-col rounded-md border border-border">
      {steps.map((s, idx) => {
        const { label: statusLabel, Icon, color } = stepMeta[s.status];
        const selected = s.id === selectedId;
        return (
          <li key={s.id} className="border-b border-border last:border-b-0">
            <button
              type="button"
              data-step
              aria-current={selected ? "step" : undefined}
              onClick={() => onSelect?.(s.id)}
              className={cn(
                `flex min-h-8 w-full items-center gap-2 px-3 py-1 text-left text-body ${focusRing} focus-visible:-outline-offset-2`,
                selected ? "bg-hover" : "hover:bg-hover",
                !onSelect && "cursor-default",
              )}
            >
              <span className="w-5 shrink-0 text-right text-label text-fg-faint tabular-nums">{idx + 1}</span>
              <Icon aria-hidden size={14} className={cn("shrink-0", color)} />
              <span className="min-w-0 flex-1 truncate text-fg">{s.title}</span>
              <span className="shrink-0 text-label text-fg-muted">{statusLabel}</span>
              {s.exitCode !== undefined && s.exitCode !== null && (
                <span className={cn("shrink-0 text-label tabular-nums", s.exitCode === 0 ? "text-fg-muted" : "text-danger")}>exit {s.exitCode}</span>
              )}
              {s.duration !== undefined && s.duration !== null && s.duration !== "" && (
                <span className="w-16 shrink-0 text-right text-label text-fg-muted tabular-nums">{s.duration}</span>
              )}
            </button>
          </li>
        );
      })}
    </ol>
  );
}

/* ---------- StepOutput ---------- */

/** Bounded plain-text output of one step. `note` is for text such as "Logs are bounded…". */
export function StepOutput({
  title,
  output,
  note,
  empty = "No output.",
  maxHeight = 240,
}: {
  title?: ReactNode;
  output: string;
  note?: ReactNode;
  empty?: string;
  maxHeight?: number;
}) {
  return (
    <div className="flex flex-col gap-1.5">
      {title && <h3 className="text-body font-semibold text-fg">{title}</h3>}
      <Code maxHeight={maxHeight}>{output === "" ? empty : output}</Code>
      {note && <p className="text-label text-fg-muted">{note}</p>}
    </div>
  );
}

/* ---------- VerificationTable ---------- */

export interface VerificationRow {
  id?: string;
  component?: ReactNode;
  check: ReactNode;
  essential: boolean;
  status: "passed" | "warning" | "failed" | "skipped" | "unknown";
  detail?: ReactNode;
}

const verifyTone: Record<VerificationRow["status"], { tone: StatusTone; label: string }> = {
  passed: { tone: "ok", label: "Passed" },
  warning: { tone: "warn", label: "Warning" },
  failed: { tone: "error", label: "Failed" },
  skipped: { tone: "neutral", label: "Skipped" },
  unknown: { tone: "warn", label: "Unknown" },
};

/** Verification results. The Component column appears only if some row has a component. */
export function VerificationTable({ rows, label = "Verification", empty = "No verification results." }: { rows: VerificationRow[]; label?: string; empty?: ReactNode }) {
  const withComponent = rows.some((r) => r.component !== undefined && r.component !== null);
  const indexed = rows.map((r, i) => ({ ...r, key: r.id ?? String(i) }));
  return (
    <DataTable
      label={label}
      empty={empty}
      rows={indexed}
      rowKey={(r) => r.key}
      columns={[
        ...(withComponent ? [{ key: "component", header: "Component", cell: (r: (typeof indexed)[number]) => r.component ?? "" }] : []),
        { key: "check", header: "Check", cell: (r) => r.check },
        { key: "essential", header: "Essential", cell: (r) => (r.essential ? "Yes" : "No") },
        { key: "status", header: "Status", cell: (r) => <Status tone={verifyTone[r.status].tone}>{verifyTone[r.status].label}</Status> },
        { key: "detail", header: "Detail", cell: (r) => <span className="break-words text-fg-muted">{r.detail ?? ""}</span> },
      ]}
    />
  );
}

/* ---------- ApprovalLayout ---------- */

export interface ApprovalSection {
  title: ReactNode;
  children: ReactNode;
}

/**
 * Approval dialog with ordered sections, a collapsed technical-details disclosure and a footer
 * (Cancel, approve). Callers pass every disclosure as a section; nothing is dropped here.
 */
export function ApprovalLayout({
  open,
  onOpenChange,
  title,
  description,
  sections,
  technicalDetails,
  technicalTitle = "Technical details",
  approveLabel,
  onApprove,
  approveDisabled = false,
  busy = false,
  busyLabel,
  cancelLabel = "Cancel",
  destructive = false,
  error,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description?: ReactNode;
  /** Shown in order, each under its own heading. */
  sections: ApprovalSection[];
  /** Digest, plan id and similar. Collapsed by default. */
  technicalDetails?: ReactNode;
  technicalTitle?: string;
  approveLabel: string;
  onApprove: () => void;
  /** For example while a required confirmation is missing. */
  approveDisabled?: boolean;
  /** While approving: the approve button is disabled and shows `busyLabel`. */
  busy?: boolean;
  busyLabel?: string;
  cancelLabel?: string;
  /** Use the danger style for the approve button. */
  destructive?: boolean;
  /** Shown above the footer. */
  error?: ReactNode;
}) {
  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={title}
      description={description}
      className="w-[min(680px,94vw)]"
      footer={
        <>
          <Button variant="secondary" onClick={() => onOpenChange(false)} disabled={busy}>
            {cancelLabel}
          </Button>
          <Button variant={destructive ? "danger" : "primary"} disabled={approveDisabled || busy} onClick={onApprove}>
            {busy && busyLabel ? busyLabel : approveLabel}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-4">
        {sections.map((s, i) => (
          <section key={i} className="flex flex-col gap-1.5 border-t border-border pt-3 first:border-t-0 first:pt-0">
            <h3 className="text-body font-semibold text-fg">{s.title}</h3>
            <div className="flex flex-col gap-1.5 text-body text-fg">{s.children}</div>
          </section>
        ))}
        {technicalDetails && (
          <details className="group rounded-md border border-border">
            <summary className={cn("cursor-pointer list-none px-3 py-1.5 text-label font-medium text-fg-muted hover:text-fg", focusRing)}>
              <span aria-hidden className="mr-1 inline-block transition-transform group-open:rotate-90">
                ›
              </span>
              {technicalTitle}
            </summary>
            <div className="flex flex-col gap-1.5 border-t border-border px-3 py-2 text-label break-all">{technicalDetails}</div>
          </details>
        )}
        {error && (
          <div role="alert" className="flex items-start gap-2 text-body text-danger">
            <CircleAlert aria-hidden size={14} className="mt-0.5 shrink-0" />
            <div className="min-w-0">{error}</div>
          </div>
        )}
      </div>
    </Dialog>
  );
}
