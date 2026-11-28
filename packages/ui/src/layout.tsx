import type { HTMLAttributes, ReactNode } from "react";
import { cn } from "./cn";

/** Titled block separated by a divider. Not a card. */
export function Section({
  title,
  aside,
  children,
  className,
}: {
  title: ReactNode;
  /** Right side of the title row: actions or a short note. */
  aside?: ReactNode;
  children: ReactNode;
  className?: string;
}) {
  return (
    <section className={cn("flex flex-col gap-3 border-t border-border pt-4 first:border-t-0 first:pt-0", className)}>
      <div className="flex min-h-6 items-center justify-between gap-3">
        <h2 className="text-section font-semibold text-fg">{title}</h2>
        {aside && <div className="flex items-center gap-2 text-label text-fg-muted">{aside}</div>}
      </div>
      {children}
    </section>
  );
}

export function PageHeader({
  title,
  description,
  actions,
  status,
  leading,
  tabs,
}: {
  title: ReactNode;
  description?: ReactNode;
  actions?: ReactNode;
  status?: ReactNode;
  /** Before the title, for example the sidebar toggle. */
  leading?: ReactNode;
  tabs?: ReactNode;
}) {
  return (
    <header className="flex flex-col gap-2 border-b border-border px-5 pt-3">
      <div className="flex items-start justify-between gap-3">
        <div className="flex min-w-0 items-start gap-2">
          {leading && <div className="-ml-1.5 flex h-7 items-center">{leading}</div>}
          <div className="flex min-w-0 flex-col gap-0.5">
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
              <h1 className="truncate text-title font-semibold text-fg">{title}</h1>
              {status}
            </div>
            {description && <div className="text-body text-fg-muted">{description}</div>}
          </div>
        </div>
        {actions && <div className="flex shrink-0 items-center gap-1.5">{actions}</div>}
      </div>
      {tabs ? <div className="-mb-px mt-1">{tabs}</div> : <div className="h-1" />}
    </header>
  );
}

/** Row of filters and actions above a list or table. */
export function Toolbar({ children, className, ...rest }: HTMLAttributes<HTMLDivElement>) {
  return (
    <div role="toolbar" className={cn("flex flex-wrap items-center gap-2", className)} {...rest}>
      {children}
    </div>
  );
}

/** Label, a large tabular value and an optional sub-line. */
export function Metric({ label, value, sub }: { label: ReactNode; value: ReactNode; sub?: ReactNode }) {
  return (
    <div className="flex min-w-0 flex-col gap-0.5">
      <div className="text-label text-fg-muted">{label}</div>
      <div className="text-metric font-semibold text-fg tabular-nums">{value}</div>
      {sub && <div className="text-label text-fg-muted tabular-nums">{sub}</div>}
    </div>
  );
}

export function Skeleton({ className }: { className?: string }) {
  return <div aria-hidden className={cn("h-3 animate-pulse rounded-sm bg-hover", className)} />;
}

/** Bounded, scrollable plain text for command output and logs. Never rendered as HTML. */
export function Code({ children, className, maxHeight = 240 }: { children: string; className?: string; maxHeight?: number }) {
  return (
    <pre
      tabIndex={0}
      style={{ maxHeight }}
      className={cn("overflow-auto rounded-md border border-border bg-sidebar p-2 font-mono text-label whitespace-pre-wrap break-words text-fg focus-visible:outline-2 focus-visible:outline-focus", className)}
    >
      {children}
    </pre>
  );
}
