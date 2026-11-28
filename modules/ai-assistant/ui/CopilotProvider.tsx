import { useMemo, useState, type ReactNode } from "react";
import type { AiContextInput } from "@ossiframe/client";
import { AssistProvider, Button, type AssistValue } from "@ossiframe/ui";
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
          className="fixed top-0 right-0 z-40 flex h-screen w-[min(440px,100vw)] flex-col gap-3 overflow-y-auto border-l border-slate-200 bg-white p-4 text-slate-900 shadow-lg dark:border-slate-800 dark:bg-slate-900 dark:text-slate-100"
        >
          <div className="flex items-center justify-between">
            <h2 className="text-base font-semibold">AI assistant</h2>
            <Button variant="ghost" size="sm" onClick={() => setOpened(null)}>
              Close
            </Button>
          </div>
          <AssistPanel key={opened.nonce} serverId={opened.serverId} context={opened.context} label={opened.label} />
        </aside>
      )}
    </AssistProvider>
  );
}
