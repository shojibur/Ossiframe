import { icons, type ModuleUi } from "@ossiframe/ui";
import { FilesPage } from "./FilesPage";

/** Optional UI for the opt-in `ssh-filesystem` module: the Files page. `id` equals the Rust module id. */
export const moduleUi: ModuleUi = { id: "ssh-filesystem", title: "Files", icon: icons.Folder, Page: FilesPage };

/** Lifecycle hooks for the server list events. The page keeps its state in the component, so there is nothing to clear. */
const nothing: (serverId: string) => void = () => {};

export const hooks = { onStale: nothing, onRemoved: nothing };
