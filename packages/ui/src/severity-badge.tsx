import { cn } from "./cn";

export type SeverityLevel = "critical" | "high" | "medium" | "low" | "info";

// Each level has its own symbol and a text label, so color is never the only signal.
const levels: Record<SeverityLevel, { label: string; symbol: string; border: string; symbolColor: string }> = {
  critical: { label: "Critical", symbol: "■", border: "border-danger", symbolColor: "text-danger" },
  high: { label: "High", symbol: "▲", border: "border-danger/50", symbolColor: "text-danger" },
  medium: { label: "Medium", symbol: "◆", border: "border-warn/60", symbolColor: "text-warn" },
  low: { label: "Low", symbol: "●", border: "border-info/60", symbolColor: "text-info" },
  info: { label: "Info", symbol: "○", border: "border-border-strong", symbolColor: "text-fg-muted" },
};

/** Small severity label: symbol plus text. */
export function SeverityBadge({ severity }: { severity: SeverityLevel }) {
  const l = levels[severity];
  return (
    <span className={cn("inline-flex items-center gap-1 rounded-sm border px-1.5 py-0.5 text-label font-medium text-fg", l.border)}>
      <span aria-hidden className={l.symbolColor}>
        {l.symbol}
      </span>
      {l.label}
    </span>
  );
}
