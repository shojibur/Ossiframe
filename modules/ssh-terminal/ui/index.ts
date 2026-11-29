import { icons, type ModuleUi } from "@ossiframe/ui";
import { TerminalPage } from "./TerminalPage";
import { closeServer } from "./terminal-store";

/** Optional UI for the opt-in `ssh-terminal` module: the Terminal tab. `id` equals the Rust module id. */
export const moduleUi: ModuleUi = { id: "ssh-terminal", title: "Terminal", icon: icons.SquareTerminal, Page: TerminalPage };

/** Optional lifecycle hooks that apps wire to the server list events. Each closes the server's terminal sessions. There is no `onConnected`: a live session must survive a no-op connect. */
export const hooks = {
  onStale: closeServer,
  onRemoved: closeServer,
};
