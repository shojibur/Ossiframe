import { icons, type ModuleUi } from "@ossiframe/ui";
import { hooks as aiHooks, moduleUi as aiUi } from "../../../modules/ai-assistant/ui";
import { hooks as logsHooks, moduleUi as logsUi } from "../../../modules/linux-logs/ui";
import { hooks as monitoringHooks, moduleUi as monitoringUi } from "../../../modules/linux-monitoring/ui";
import { clearServer as clearInventory, loadServerInfo, markStale as markInventoryStale } from "../../../modules/linux-inventory/ui";
import { hooks as auditHooks, moduleUis as auditUis } from "../../../modules/linux-audit/ui";

/**
 * Module pages shown by Doctor, in sidebar order: Overview, the Audit group, then Monitoring, Logs and Assistant.
 * Keep in step with the modules registered in Rust. Reports reads saved results, so it works while disconnected.
 */
export const pages: ModuleUi[] = [
  // Overview and the Audit group, from the linux-audit module.
  ...auditUis,
  { ...monitoringUi, icon: icons.Activity },
  { ...logsUi, icon: icons.ScrollText },
  { ...aiUi, icon: icons.Sparkles },
];
export { loadServerInfo };

/** Connection data is out of date: mark both the inventory and the assessment as stale. */
export function markStale(serverId: string) {
  markInventoryStale(serverId);
  auditHooks.onStale(serverId);
  monitoringHooks.onStale(serverId);
  logsHooks.onStale(serverId);
  aiHooks.onStale(serverId);
}

/** A connect succeeded. Results from another endpoint are dropped. */
export function onConnected(serverId: string) {
  void loadServerInfo(serverId);
  auditHooks.onConnected(serverId);
  monitoringHooks.onConnected(serverId);
  logsHooks.onConnected(serverId);
  aiHooks.onConnected(serverId);
}

export function clearServer(serverId: string) {
  clearInventory(serverId);
  auditHooks.onRemoved(serverId);
  monitoringHooks.onRemoved(serverId);
  logsHooks.onRemoved(serverId);
  aiHooks.onRemoved(serverId);
}
