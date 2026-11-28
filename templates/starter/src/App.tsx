import { ServerWorkspace } from "@ossiframe/ui";
{{copilot_import}}
import { onConnected, onRemoved, onStale, pages } from "./modules";

export function App() {
  return (
    {{copilot_open}}
    <ServerWorkspace
      title="{{product_name}}"
      pages={pages}
      onStale={onStale}
      onConnected={onConnected}
      onRemoved={onRemoved}
    />
    {{copilot_close}}
  );
}
