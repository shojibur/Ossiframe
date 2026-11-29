import { icons, type ModuleUi } from "@ossiframe/ui";
import { aiApi } from "@ossiframe/client";
import { AssistantPage } from "./AssistantPage";

export { CopilotProvider } from "./CopilotProvider";

/** Optional UI for the `ai-assistant` module: the Assistant tab. */
export const moduleUi: ModuleUi = { id: "ai-assistant", title: "Assistant", icon: icons.Sparkles, Page: AssistantPage };

// The conversation lives in the backend. Drop it when the connection data is stale or the server is removed.
const clear = (serverId: string) => void aiApi.clear(serverId).catch(() => undefined);

/** Optional lifecycle hooks that apps wire to the server list events. */
export const hooks = {
  onConnected: clear,
  onStale: clear,
  onRemoved: clear,
};
