// Typed wrappers for the `audit_*` report commands of `linux-audit` (modules/linux-audit/src/commands.rs).
// Mirrors `ReportInput` in modules/linux-audit/src/report.rs. Keep in sync with the Rust definitions.
// The frontend never supplies a file path or file content: Rust opens the save dialog.
import { auditReportApi } from "@ossiframe/client";
import type { CheckResult, StepResult } from "./audit-types";

export type ReportFormat = "json" | "html";

export interface ReportServer {
  profileName: string;
  /** The configured connection address. Omitted from the report when `redactHost` is set. */
  host: string;
  port: number;
  hostname: string | null;
  os: string | null;
  kernel: string | null;
}

export interface ReportScan {
  startedAt: string;
  finishedAt: string | null;
  /** Steps that ran to the end. */
  completedSteps: string[];
  stale: boolean;
}

export interface ReportInput {
  server: ReportServer;
  scan: ReportScan;
  steps: StepResult[];
  redactHost: boolean;
}

export type { CheckResult };

/** Builds the report text for the preview. No I/O. */
export const buildReport = (format: ReportFormat, report: ReportInput) => auditReportApi.build({ format, report });
/** Saves the report where the user chooses. Resolves `false` when the user cancels the dialog. */
export const saveReport = (format: ReportFormat, report: ReportInput) => auditReportApi.save({ format, report });
