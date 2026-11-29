import { icons, type ModuleUi } from "@ossiframe/ui";
import { Monitoring } from "./Monitoring";
import { clearServer, removeServer } from "./store";
export { clearServer, removeServer } from "./store";
/** Optional UI for the `linux-monitoring` module. `id` equals the Rust module id. */
export const moduleUi: ModuleUi = {
  id: "linux-monitoring",
  title: "Monitoring",
  icon: icons.Activity,
  Page: Monitoring,
};
/** Lifecycle hooks: history is dropped when the server disconnects, reconnects or is removed. */
export const hooks = {
  onStale: clearServer,
  onConnected: clearServer,
  onRemoved: removeServer,
};
