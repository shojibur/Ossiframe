import { CircleX, Inbox, Lock, PlugZap } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { Button } from "./button";
import { Code, Skeleton } from "./layout";
import { Mono } from "./status";

function StateFrame({ icon, title, children, action, role }: { icon: ReactNode; title: ReactNode; children?: ReactNode; action?: ReactNode; role?: "alert" | "status" }) {
  return (
    <div role={role} className="mx-auto flex w-full max-w-md flex-col items-center gap-2 px-4 py-12 text-center">
      <span aria-hidden className="text-fg-faint">
        {icon}
      </span>
      <h2 className="text-section font-semibold text-fg">{title}</h2>
      {children && <div className="flex w-full flex-col items-center gap-2 text-body text-fg-muted">{children}</div>}
      {action && <div className="mt-1 flex items-center gap-2">{action}</div>}
    </div>
  );
}

/** Quiet skeleton rows. The text label appears only if loading takes longer than 300 ms. */
export function LoadingState({ label = "Loading…", rows = 4 }: { label?: string; rows?: number }) {
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    const t = window.setTimeout(() => setSlow(true), 300);
    return () => window.clearTimeout(t);
  }, []);
  return (
    <div role="status" aria-busy="true" className="flex flex-col gap-2.5 py-2">
      <span className={slow ? "text-label text-fg-muted" : "sr-only"}>{label}</span>
      {Array.from({ length: rows }, (_, i) => (
        <Skeleton key={i} className={i % 3 === 2 ? "w-2/5" : i % 3 === 1 ? "w-4/5" : "w-full"} />
      ))}
    </div>
  );
}

/** One sentence and at most one action. */
export function EmptyState({ title, description, action, icon }: { title: string; description?: ReactNode; action?: ReactNode; icon?: ReactNode }) {
  return (
    <StateFrame icon={icon ?? <Inbox size={20} />} title={title} action={action}>
      {description}
    </StateFrame>
  );
}

/** The backend's message, plus exit code and a bounded stderr excerpt when there are some. */
export function ErrorState({
  title = "Something went wrong",
  message,
  exitCode,
  stderr,
  onRetry,
}: {
  title?: string;
  message: string;
  exitCode?: number | null;
  stderr?: string | null;
  onRetry?: () => void;
}) {
  return (
    <StateFrame
      role="alert"
      icon={<CircleX size={20} className="text-danger" />}
      title={title}
      action={onRetry && <Button variant="secondary" onClick={onRetry}>Retry</Button>}
    >
      <p className="break-words">{message}</p>
      {exitCode !== undefined && exitCode !== null && <p>Exit code {exitCode}</p>}
      {stderr && <Code className="w-full text-left" maxHeight={160}>{stderr}</Code>}
    </StateFrame>
  );
}

/** The server is not connected. Shows the endpoint and pinned host key when given, and a Connect action. */
export function DisconnectedState({
  message = "Connect to this server to continue.",
  endpoint,
  hostKey,
  onConnect,
  connecting = false,
}: {
  message?: ReactNode;
  endpoint?: string;
  /** Pinned host key fingerprint text, or `null` when none is pinned yet. Leave `undefined` to hide the line. */
  hostKey?: string | null;
  onConnect?: () => void;
  connecting?: boolean;
}) {
  return (
    <StateFrame
      role="status"
      icon={<PlugZap size={20} />}
      title="Not connected"
      action={
        onConnect && (
          <Button onClick={onConnect} disabled={connecting}>
            {connecting ? "Connecting…" : "Connect"}
          </Button>
        )
      }
    >
      <p>{message}</p>
      {endpoint && <Mono className="text-fg">{endpoint}</Mono>}
      {hostKey !== undefined && (
        <p className="w-full text-label">
          Pinned host key: {hostKey ? <Mono className="break-normal [overflow-wrap:anywhere]">{hostKey}</Mono> : "none yet. It is shown for you to confirm on the first connection."}
        </p>
      )}
    </StateFrame>
  );
}

/** Not allowed or not supported here, with the reason. */
export function UnavailableState({ title = "Not available", reason }: { title?: string; reason: ReactNode }) {
  return (
    <StateFrame role="status" icon={<Lock size={20} />} title={title}>
      {reason}
    </StateFrame>
  );
}
