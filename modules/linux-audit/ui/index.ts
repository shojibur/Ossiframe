import { icons, type ModuleUi } from "@ossiframe/ui";
import { diagnosticsUi, networkUi, overviewUi, reportsUi, securityUi, servicesUi, softwareUi } from "./pages";
import { clearServer, markStale, reconcileEndpoint } from "./scan-store";
/**
 * UI of the read-only `linux-audit` module: the combined Overview (inventory and assessment) and the Audit pages.
 * Reports reads saved results, so it works while disconnected.
 */
export const moduleUis: ModuleUi[] = [
  { ...overviewUi, icon: icons.LayoutDashboard },
  { ...diagnosticsUi, group: "Audit", icon: icons.Stethoscope },
  { ...securityUi, group: "Audit", icon: icons.ShieldCheck },
  { ...networkUi, group: "Audit", icon: icons.Network },
  { ...servicesUi, group: "Audit", icon: icons.Cpu },
  { ...softwareUi, group: "Audit", icon: icons.Package },
  { ...reportsUi, group: "Audit", icon: icons.FileText, offline: true },
];
/**
 * The combined Overview keeps the inventory page's id (`linux-inventory`), so links to it keep working. It replaces
 * the inventory module's own page when both are composed; no other page id is shared.
 */
export const replaces: string[] = ["linux-inventory"];
/** Lifecycle hooks for the assessment only. The inventory module's own hooks handle server information. */
export const hooks = {
  onStale: markStale,
  onConnected: (serverId: string) => void reconcileEndpoint(serverId),
  onRemoved: clearServer,
};
