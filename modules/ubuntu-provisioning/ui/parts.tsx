import { useEffect } from "react";
import type { ComponentInfo, OperationState, ServerClass, SudoMode } from "@ossiframe/client";
import { Status, type Tone } from "@ossiframe/ui";
import { loadComponents, useComponents } from "./store";

/** Module-specific helpers. Layout comes from `@ossiframe/ui`. */
/** Loads the component list once and returns it. Remote text is never interpreted. */
export function useComponentList(): { list: ComponentInfo[] | null; error: string | null } {
  const c = useComponents();
  useEffect(() => {
    if (!c.list && !c.error) void loadComponents();
  }, [c.list, c.error]);
  return c;
}

export function Bullets({ items }: { items: string[] }) {
  if (items.length === 0) return <p className="text-body text-fg-muted">None.</p>;
  return (
    <ul className="list-disc space-y-1 pl-5 text-body text-fg">
      {items.map((t, i) => (
        <li key={i}>{t}</li>
      ))}
    </ul>
  );
}

export const CLASS_LABEL: Record<ServerClass, string> = {
  fresh: "Fresh server",
  existingUnmanaged: "Existing server not managed by Ossiframe",
  ossiframeManaged: "Server provisioned by Ossiframe",
  partial: "Partially provisioned (earlier operation did not finish)",
};

export const SUDO_LABEL: Record<SudoMode, string> = {
  passwordless: "Passwordless sudo available",
  passwordRequired: "sudo needs a password (not supported)",
  notPermitted: "This user is not permitted to use sudo",
  unavailable: "sudo is not available",
};

export const STATE: Record<OperationState, [Tone, string]> = {
  pending: ["neutral", "Pending"],
  running: ["busy", "Running"],
  verifying: ["busy", "Verifying"],
  succeeded: ["ok", "Succeeded"],
  failed: ["error", "Failed"],
  cancelled: ["neutral", "Cancelled"],
  unknownOutcome: ["warn", "Unknown outcome"],
};

export function OperationStateBadge({ state }: { state: OperationState }) {
  const [tone, label] = STATE[state];
  return <Status tone={tone}>{label}</Status>;
}

export function mb(n: number | null): string {
  if (n === null) return "unknown";
  return n >= 1024 ? `${(n / 1024).toFixed(1)} GiB` : `${n} MiB`;
}
