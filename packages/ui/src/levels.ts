/** Usage level of a percentage, used to colour bars and to word summaries. */
export type Level = "normal" | "warn" | "critical";

/** Thresholds shared by bars and the health summary: 75% warns, 90% is critical. */
export const WARN_AT = 75;
export const CRITICAL_AT = 90;

export function levelOf(percent: number | null | undefined, warnAt = WARN_AT, criticalAt = CRITICAL_AT): Level | null {
  if (percent === null || percent === undefined || !Number.isFinite(percent)) return null;
  if (percent >= criticalAt) return "critical";
  if (percent >= warnAt) return "warn";
  return "normal";
}
