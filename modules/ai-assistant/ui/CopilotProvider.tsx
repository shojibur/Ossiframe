import { useMemo, useState, type ReactNode } from "react";
import type { AiContextInput } from "@ossiframe/client";
import { AssistProvider, Button, ResizeHandle, useResizable, type AssistValue } from "@ossiframe/ui";
import { AssistPanel } from "./AssistPanel";

interface Opened {
  serverId: string;
  context: AiContextInput;
  label: string;
  /** Changes on every open so the panel state resets. */
  nonce: number;
}

/**
 * Implements the assistant hook for apps. Wrap the app UI in it. `open()` shows a
 * right-side panel. It does not contact the AI provider: the panel asks the user
 * to click Send first.
 */
export function CopilotProvider({ children }: { children: ReactNode }) {
  const [opened, setOpened] = useState<Opened | null>(null);
  const panel = useResizable({ storageKey: "ossiframe.assistant.width", min: 320, max: 720, default: 420, side: "left" });
  const value = useMemo<AssistValue>(
    () => ({
      open: (serverId, context, label) => setOpened((o) => ({ serverId, context, label, nonce: (o?.nonce ?? 0) + 1 })),
    }),
    [],
  );
  return (
    <AssistProvider value={value}>
      {children}
      {opened && (
        <aside
          aria-label="AI assistant"
          style={{ width: `min(${panel.width}px, 100vw)` }}
          className="fixed top-0 right-0 z-40 flex h-screen flex-col border-l border-border bg-raised text-fg shadow-lg"
        >
          <ResizeHandle resizable={panel} label="Resize assistant panel" />
          <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-4">
            <div className="flex items-center justify-between">
              <h2 className="text-section font-semibold">AI assistant</h2>
              <Button variant="ghost" size="sm" onClick={() => setOpened(null)}>
                Close
              </Button>
          </div>
          <AssistPanel key={opened.nonce} serverId={opened.serverId} context={opened.context} label={opened.label} />
          </div>
        </aside>
      )}
    </AssistProvider>
  );
}
