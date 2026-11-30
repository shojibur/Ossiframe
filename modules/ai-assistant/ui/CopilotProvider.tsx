import { useMemo, useState, type ReactNode } from "react";
import type { AiContextInput } from "@ossiframe/client";
import { AssistProvider, ResizeHandle, useResizable, type AssistValue } from "@ossiframe/ui";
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
 * right-side panel next to the app, which narrows to make room. It does not contact the AI provider: the panel asks the user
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
      {/* The panel sits beside the app and narrows it, so it never covers page content. */}
      <div className="flex h-full">
        <div className="h-full min-w-0 flex-1">{children}</div>
        {opened && (
        <aside
          aria-label="AI assistant"
          style={{ width: `min(${panel.width}px, 60vw)` }}
          className="relative flex h-full shrink-0 flex-col border-l border-border bg-raised text-fg"
        >
          <ResizeHandle resizable={panel} label="Resize assistant panel" />
          <AssistPanel
            key={opened.nonce}
            serverId={opened.serverId}
            context={opened.context}
            label={opened.label}
            onClose={() => setOpened(null)}
            className="h-full"
          />
        </aside>
        )}
      </div>
    </AssistProvider>
  );
}
