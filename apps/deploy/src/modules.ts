import type { ModuleUi } from "@ossiframe/ui";
import { hooks as inventoryHooks, moduleUi as inventoryUi } from "../../../modules/linux-inventory/ui";
import { hooks as provisioningHooks, moduleUis as provisioningUis } from "../../../modules/ubuntu-provisioning/ui";
import { hooks as aiHooks, moduleUi as aiUi } from "../../../modules/ai-assistant/ui";
import { hooks as logsHooks, moduleUi as logsUi } from "../../../modules/linux-logs/ui";
import { hooks as monitoringHooks, moduleUi as monitoringUi } from "../../../modules/linux-monitoring/ui";
import { hooks as terminalHooks, moduleUi as terminalUi } from "../../../modules/ssh-terminal/ui";
import { hooks as appHooks, moduleUi as appUi } from "../../../modules/app-deploy/ui";

/** Module pages shown by Deploy. Keep in step with the modules registered in Rust. */
export const pages: ModuleUi[] = [inventoryUi, monitoringUi, logsUi, ...provisioningUis, appUi, terminalUi, aiUi];

/** Combined lifecycle hooks of the registered modules. */
export function markStale(serverId: string) {
  inventoryHooks.onStale(serverId);
  provisioningHooks.onStale(serverId);
  monitoringHooks.onStale(serverId);
  logsHooks.onStale(serverId);
  terminalHooks.onStale(serverId);
  aiHooks.onStale(serverId);
}

export function onConnected(serverId: string) {
  inventoryHooks.onConnected(serverId);
  monitoringHooks.onConnected(serverId);
  logsHooks.onConnected(serverId);
  aiHooks.onConnected(serverId);
}

export function clearServer(serverId: string) {
  inventoryHooks.onRemoved(serverId);
  provisioningHooks.onRemoved(serverId);
  appHooks.onRemoved(serverId);
  monitoringHooks.onRemoved(serverId);
  logsHooks.onRemoved(serverId);
  terminalHooks.onRemoved(serverId);
  aiHooks.onRemoved(serverId);
}
