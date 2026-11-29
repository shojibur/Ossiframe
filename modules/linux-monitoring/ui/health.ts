// Plain-language health summary of the newest sample. Pure: no React, no I/O.
//
// Thresholds (documented in docs/design-system.md and the S15 design):
//   CPU, memory      75% warns, 90% is critical
//   swap in use      50% warns (swap that busy means memory pressure)
//   filesystem       85% warns, 95% is critical
// A value that is missing is skipped and listed in `unknown`; nothing is guessed.
import type { Entry, Filesystem } from "./metrics";

export type HealthLevel = "ok" | "warn" | "critical" | "unknown";

export interface Finding {
  level: "warn" | "critical";
  /** Short, for example "Memory is almost full". */
  title: string;
  /** What it means and what to look at. */
  detail: string;
}

export interface Assessment {
  level: HealthLevel;
  findings: Finding[];
  /** Names of the checks that could not be made, for example "CPU (needs two samples)". */
  unknown: string[];
}

export const CPU_WARN = 75;
export const CPU_CRITICAL = 90;
export const MEMORY_WARN = 75;
export const MEMORY_CRITICAL = 90;
export const SWAP_WARN = 50;
export const DISK_WARN = 85;
export const DISK_CRITICAL = 95;

const pct = (v: number) => `${Math.round(v)}%`;

export function assess(last: Entry | undefined, filesystems: Filesystem[]): Assessment {
  if (!last) return { level: "unknown", findings: [], unknown: ["everything (no sample yet)"] };
  const findings: Finding[] = [];
  const unknown: string[] = [];

  if (last.cpu === null) {
    unknown.push("CPU (needs two samples)");
  } else if (last.cpu >= CPU_CRITICAL) {
    findings.push({
      level: "critical",
      title: "The processor is saturated",
      detail: `CPU is at ${pct(last.cpu)}. Work may be slow. Open Processes below to see what is using it.`,
    });
  } else if (last.cpu >= CPU_WARN) {
    findings.push({
      level: "warn",
      title: "The processor is busy",
      detail: `CPU is at ${pct(last.cpu)}. This is fine for a short burst. If it stays high, check Processes below.`,
    });
  }

  if (last.memTotalKb > 0) {
    const mem = (last.memUsedKb / last.memTotalKb) * 100;
    if (mem >= MEMORY_CRITICAL) {
      findings.push({
        level: "critical",
        title: "Memory is almost full",
        detail: `${pct(mem)} of memory is in use. Programs may be stopped by the system. Look for a process that uses a lot of memory, or add memory or swap.`,
      });
    } else if (mem >= MEMORY_WARN) {
      findings.push({
        level: "warn",
        title: "Memory use is high",
        detail: `${pct(mem)} of memory is in use. Keep an eye on it, especially if it keeps rising.`,
      });
    }
  } else {
    unknown.push("memory");
  }

  if (last.swapTotalKb > 0) {
    const swap = (last.swapUsedKb / last.swapTotalKb) * 100;
    if (swap >= SWAP_WARN) {
      findings.push({
        level: "warn",
        title: "The server is using a lot of swap",
        detail: `${pct(swap)} of swap is in use. The server is short of memory and may be slow.`,
      });
    }
  }

  if (filesystems.length === 0) {
    unknown.push("disk space");
  } else {
    for (const f of filesystems) {
      const total = f.usedBytes + f.availableBytes;
      if (total <= 0) continue;
      const used = (f.usedBytes / total) * 100;
      if (used >= DISK_CRITICAL) {
        findings.push({
          level: "critical",
          title: `${f.mount} is almost full`,
          detail: `${pct(used)} of ${f.mount} is used. Writes may start to fail. Free some space soon.`,
        });
      } else if (used >= DISK_WARN) {
        findings.push({
          level: "warn",
          title: `${f.mount} is filling up`,
          detail: `${pct(used)} of ${f.mount} is used. Plan to free space or add storage.`,
        });
      }
    }
  }

  findings.sort((a, b) => (a.level === b.level ? 0 : a.level === "critical" ? -1 : 1));
  const level: HealthLevel = findings.some((f) => f.level === "critical")
    ? "critical"
    : findings.length > 0
      ? "warn"
      : unknown.length > 0 && last.cpu === null && last.memTotalKb <= 0
        ? "unknown"
        : "ok";
  return { level, findings, unknown };
}
