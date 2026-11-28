// Hook that lets any page offer "Analyze with AI" without depending on the
// assistant module. An app wraps its UI in a provider (from the ai-assistant
// module UI). Without a provider, AssistButton renders nothing.
import { createContext, useContext, type ReactNode } from "react";
import type { AiContextInput } from "@ossiframe/client";
import { Button } from "./button";

export interface AssistValue {
  /** Opens the assistant panel. Opening does not contact the AI provider. */
  open(serverId: string, context: AiContextInput, label: string): void;
}

const AssistContext = createContext<AssistValue | null>(null);

export function AssistProvider({ value, children }: { value: AssistValue; children: ReactNode }) {
  return <AssistContext.Provider value={value}>{children}</AssistContext.Provider>;
}

export function useAssist(): AssistValue | null {
  return useContext(AssistContext);
}

export interface AssistButtonProps {
  serverId: string;
  context: AiContextInput;
  label: string;
  children?: ReactNode;
}

/** Small secondary button. Calls `open` only on click. Renders nothing without a provider. */
export function AssistButton({ serverId, context, label, children }: AssistButtonProps) {
  const assist = useAssist();
  if (!assist) return null;
  return (
    <Button variant="secondary" size="sm" onClick={() => assist.open(serverId, context, label)}>
      {children ?? label}
    </Button>
  );
}
