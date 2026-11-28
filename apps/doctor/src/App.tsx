import { ServerWorkspace } from "@ossiframe/ui";
import { CopilotProvider } from "../../../modules/ai-assistant/ui";
import { clearServer, markStale, onConnected, pages } from "./modules";

export function App() {
  return (
    <CopilotProvider>
      <ServerWorkspace
        title="Ossiframe Doctor"
        pages={pages}
        onStale={markStale}
        onConnected={onConnected}
        onRemoved={clearServer}
      />
    </CopilotProvider>
  );
}
