import { icons, type ModuleUi } from "@ossiframe/ui";
import { LogsPage } from "./LogsPage";
import { clearLogs } from "./logs-store";
export { clearLogs } from "./logs-store";
/** Optional UI for the `linux-logs` module. `id` equals the Rust module id. */
export const moduleUi: ModuleUi = {
  id: "linux-logs",
  title: "Logs",
  icon: icons.ScrollText,
  Page: LogsPage,
};
/**
 * Optional lifecycle hooks that generated apps wire to the server list events. Log text is kept
 * in memory only and is dropped when the connection data is stale, on reconnect and on removal.
 */
export const hooks = {
  onStale: clearLogs,
  onConnected: clearLogs,
  onRemoved: clearLogs,
};
