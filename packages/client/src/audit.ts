// Transport for the `audit_*` report commands of `linux-audit` (modules/linux-audit/src/commands.rs).
// The request types live with the audit UI in modules/linux-audit/ui/report-api.ts.
// The frontend never supplies a file path: Rust opens the save dialog.
import { call } from "./call";
export const auditReportApi = {
  /** Builds the report text for a preview. No I/O. */
  build: (request: object) => call<string>("audit_build_report", { request }),
  /** Saves the report where the user chooses. Resolves `false` when the user cancels the dialog. */
  save: (request: object) => call<boolean>("audit_save_report", { request }),
};
