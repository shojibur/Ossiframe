import { icons, type ModuleUi } from "@ossiframe/ui";
import {
  hooks as inventoryHooks,
  moduleUi as inventoryUi,
} from "../../../modules/linux-inventory/ui";
import {
  hooks as provisioningHooks,
  moduleUis as provisioningUis,
} from "../../../modules/ubuntu-provisioning/ui";
import {
  hooks as aiHooks,
  moduleUi as aiUi,
} from "../../../modules/ai-assistant/ui";
import {
  hooks as logsHooks,
  moduleUi as logsUi,
} from "../../../modules/linux-logs/ui";
import {
  hooks as monitoringHooks,
  moduleUi as monitoringUi,
} from "../../../modules/linux-monitoring/ui";
import {
  hooks as filesHooks,
  moduleUi as filesUi,
} from "../../../modules/ssh-filesystem/ui";
import {
  hooks as tunnelHooks,
  moduleUi as tunnelUi,
} from "../../../modules/ssh-tunnel/ui";
import {
  hooks as terminalHooks,
  moduleUi as terminalUi,
} from "../../../modules/ssh-terminal/ui";
import {
  hooks as appHooks,
  moduleUi as appUi,
} from "../../../modules/app-deploy/ui";

/** Provisioning is one sidebar entry; its pages are tabs in this order. Software comes first. */
const provisioningOrder = [
  "software",
  "preflight",
  "plan",
  "operation",
  "history",
];
const provisioningPages: ModuleUi[] = provisioningOrder.flatMap((name) => {
  const page = provisioningUis.find(
    (p) => p.id === `ubuntu-provisioning/${name}`,
  );
  // Operation and History read local records and stay reachable while disconnected,
  // so an UnknownOutcome and its recovery guidance remain visible after a dropped connection.
  const offline = name === "history" || name === "operation";
  return page
    ? [
        {
          ...page,
          // Inside Deploy's Provisioning tabs the short title is unambiguous.
          ...(name === "software" ? { title: "Software" } : {}),
          section: "Provisioning",
          icon: icons.Package,
          ...(offline ? { offline: true } : {}),
        },
      ]
    : [];
});

/**
 * Module pages shown by Deploy, in sidebar order. Keep in step with the modules registered in Rust.
 * The app decides grouping and icons; the page components are unchanged.
 */
export const pages: ModuleUi[] = [
  { ...inventoryUi, title: "Overview", icon: icons.LayoutDashboard },
  // Application records are local; creating or deploying still needs a connection.
  { ...appUi, icon: icons.Boxes, offline: true },
  ...provisioningPages,
  { ...monitoringUi, icon: icons.Activity },
  { ...logsUi, icon: icons.ScrollText },
  { ...filesUi, icon: icons.Folder },
  { ...tunnelUi, icon: icons.Cable },
  { ...terminalUi, icon: icons.SquareTerminal },
  { ...aiUi, icon: icons.Sparkles },
];

/** Combined lifecycle hooks of the registered modules. */
export function markStale(serverId: string) {
  inventoryHooks.onStale(serverId);
  provisioningHooks.onStale(serverId);
  monitoringHooks.onStale(serverId);
  logsHooks.onStale(serverId);
  filesHooks.onStale(serverId);
  tunnelHooks.onStale(serverId);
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
  filesHooks.onRemoved(serverId);
  tunnelHooks.onRemoved(serverId);
  terminalHooks.onRemoved(serverId);
  aiHooks.onRemoved(serverId);
}
