import { icons, type ModuleUi } from "@ossiframe/ui";
import { TunnelsPage } from "./TunnelsPage";
/** Optional UI for the opt-in `ssh-tunnel` module: the Tunnels page. `id` equals the Rust module id. */
export const moduleUi: ModuleUi = { id: "ssh-tunnel", title: "Tunnels", icon: icons.Cable, Page: TunnelsPage };
/** Lifecycle hooks for the server list events. The page keeps its state in the component, so there is nothing to clear. */
const nothing: (serverId: string) => void = () => {};
export const hooks = { onStale: nothing, onRemoved: nothing };
