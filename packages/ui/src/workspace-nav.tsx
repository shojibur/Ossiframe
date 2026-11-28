import { createContext, useContext, type ReactNode } from "react";
import { cn } from "./cn";
import { focusRing } from "./styles";

export interface WorkspaceNav {
  /** True when a page with this `ModuleUi.id` is registered and a server is selected. */
  canGoTo(pageId: string): boolean;
  /** Selects the page (or its section tab) for the current server. Does nothing if `canGoTo` is false. */
  goTo(pageId: string): void;
}

const none: WorkspaceNav = { canGoTo: () => false, goTo: () => undefined };

/** Provided by `ServerWorkspace`. */
export const WorkspaceNavContext = createContext<WorkspaceNav>(none);

/** Page navigation for the current server. Outside a `ServerWorkspace`, `canGoTo` always returns false. */
export function useWorkspaceNav(): WorkspaceNav {
  return useContext(WorkspaceNavContext);
}

/**
 * Link to another workspace page by `ModuleUi.id`. Renders a link-styled button when the page is
 * available, otherwise `fallback` (plain text, or nothing).
 */
export function PageLink({ to, children, fallback }: { to: string; children: ReactNode; fallback?: ReactNode }) {
  const nav = useWorkspaceNav();
  if (!nav.canGoTo(to)) return <>{fallback ?? children}</>;
  return (
    <button
      type="button"
      onClick={() => nav.goTo(to)}
      className={cn("inline cursor-pointer rounded-sm text-accent underline underline-offset-2 hover:opacity-80", focusRing)}
    >
      {children}
    </button>
  );
}
