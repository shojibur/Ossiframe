import { icons, type ModuleUi } from "@ossiframe/ui";
import { hooks as aiHooks, moduleUi as aiUi } from "../../../modules/ai-assistant/ui";
import { hooks as logsHooks, moduleUi as logsUi } from "../../../modules/linux-logs/ui";
import { hooks as monitoringHooks, moduleUi as monitoringUi } from "../../../modules/linux-monitoring/ui";
import { clearServer as clearInventory, loadServerInfo, markStale as markInventoryStale } from "../../../modules/linux-inventory/ui";
import { diagnosticsUi, networkUi, overviewUi, reportsUi, securityUi, servicesUi, softwareUi } from "./pages";
import { clearServer as clearScan, markStale as markScanStale, reconcileEndpoint } from "./scan-store";

/**
 * Module pages shown by Doctor, in sidebar order: Overview, the Audit group, then Monitoring, Logs and Assistant.
 * Keep in step with the modules registered in Rust. Reports reads saved results, so it works while disconnected.
 */
export const pages: ModuleUi[] = [
  { ...overviewUi, icon: icons.LayoutDashboard },
  { ...diagnosticsUi, group: "Audit", icon: icons.Stethoscope },
  { ...securityUi, group: "Audit", icon: icons.ShieldCheck },
  { ...networkUi, group: "Audit", icon: icons.Network },
  { ...servicesUi, group: "Audit", icon: icons.Cpu },
  { ...softwareUi, group: "Audit", icon: icons.Package },
  { ...reportsUi, group: "Audit", icon: icons.FileText, offline: true },
  { ...monitoringUi, icon: icons.Activity },
  { ...logsUi, icon: icons.ScrollText },
  { ...aiUi, icon: icons.Sparkles },
];
export { loadServerInfo };

/** Connection data is out of date: mark both the inventory and the assessment as stale. */
export function markStale(serverId: string) {
  markInventoryStale(serverId);
  markScanStale(serverId);
  monitoringHooks.onStale(serverId);
  logsHooks.onStale(serverId);
  aiHooks.onStale(serverId);
}

/** A connect succeeded. Results from another endpoint are dropped. */
export function onConnected(serverId: string) {
  void loadServerInfo(serverId);
  void reconcileEndpoint(serverId);
  monitoringHooks.onConnected(serverId);
  logsHooks.onConnected(serverId);
  aiHooks.onConnected(serverId);
}

export function clearServer(serverId: string) {
  clearInventory(serverId);
  clearScan(serverId);
  monitoringHooks.onRemoved(serverId);
  logsHooks.onRemoved(serverId);
  aiHooks.onRemoved(serverId);
}
