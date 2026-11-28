import { useState } from "react";
import { appsApi, toIpcError, type PlanDto } from "@ossiframe/client";
import {
  ApprovalLayout,
  KeyValue,
  Mono,
  Notice,
  errorMessage,
  type ApprovalSection,
} from "@ossiframe/ui";
import { Bullets } from "./parts";
import { setView } from "./store";
export interface PlanSummary {
  /** What the plan is for, shown at the top, for example "Create application". */
  action: string;
  slug: string;
  appId: string | null;
  /** Rows describing the application (type, domain, repository). */
  rows: [string, string][];
  /** Things the plan creates that the plan's file list does not name. */
  creates: string[];
  /** The plan creates a database whose password only the server keeps. */
  database: boolean;
  /** Go back to the application list when the operation succeeds (for example after removal). */
  returnToList?: boolean;
}
/**
 * Final review before anything changes on the server. Everything shown comes from the
 * plan the backend returned. Approving sends only the server id, plan id and digest.
 */
export function ApprovePlanDialog({
  serverId,
  dto,
  summary,
  connected,
  onClose,
}: {
  serverId: string;
  dto: PlanDto;
  summary: PlanSummary;
  connected: boolean;
  onClose: () => void;
}) {
  const { plan } = dto;
  const t = plan.target;
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  async function approve() {
    setBusy(true);
    setError(null);
    try {
      const started = await appsApi.approvePlan(
        serverId,
        dto.planId,
        dto.digest,
      );
      setView(serverId, {
        kind: "operation",
        operationId: started.operationId,
        slug: summary.slug,
        appId: summary.appId ?? t.appId ?? null,
        returnToList: summary.returnToList === true,
      });
      onClose();
    } catch (e) {
      setError(errorMessage(toIpcError(e)));
      setBusy(false);
    }
  }
  const creates = [
    ...summary.creates,
    ...plan.files.map((f) => `${f.path}: ${f.description}`),
  ];
  const minutes = Math.max(1, Math.round(dto.expiresInSecs / 60));
  const sections: ApprovalSection[] = [];
  if (!connected || dto.warnings.length > 0) {
    sections.push({
      title: "Before you approve",
      children: (
        <>
          {!connected && (
            <Notice tone="warn">
              The server is not connected. Connect it to approve.
            </Notice>
          )}
          {dto.warnings.map((w) => (
            <Notice key={w.id} tone="warn">
              {w.message}
            </Notice>
          ))}
        </>
      ),
    });
  }
  sections.push(
    {
      title: "Target and application",
      children: (
        <KeyValue
          rows={[
            ["Target server", `${t.name} (${t.user}@${t.host}:${t.port})`],
            ["Application", summary.slug],
            ...summary.rows,
          ]}
        />
      ),
    },
    {
      title: `Steps (${plan.steps.length})`,
      children: (
        <ol className="list-decimal space-y-1 pl-5">
          {plan.steps.map((s) => (
            <li key={s.id}>{s.title}</li>
          ))}
        </ol>
      ),
    },
    {
      title: "Commands that run as root",
      children: (
        <>
          {plan.privileges.length === 0 ? (
            <p className="text-fg-muted">No command runs as root.</p>
          ) : (
            <Bullets items={plan.privileges} />
          )}
          <p className="text-fg-muted">
            Everything inside the application's folder runs as its own Linux
            user, not as root.
          </p>
        </>
      ),
    },
  );
  if (creates.length > 0)
    sections.push({
      title: "What is created or written",
      children: <Bullets items={creates} />,
    });
  if (plan.services.length > 0) {
    sections.push({
      title: "Services affected",
      children: (
        <Bullets items={plan.services.map((s) => `${s.unit}: ${s.effect}`)} />
      ),
    });
  }
  sections.push(
    {
      title: "If something goes wrong",
      children: (
        <ul className="list-disc space-y-1 pl-5">
          <li>
            There is no automatic rollback. A failed step stops the operation
            and leaves what already happened in place.
          </li>
          <li>
            If Ossiframe loses the connection, the outcome is shown as unknown.
            Nothing is retried automatically.
          </li>
          {summary.database && (
            <li>
              The database password is generated on the server and stored only
              in the application's <Mono>shared/.env</Mono>. It is never shown
              here or saved by Ossiframe.
            </li>
          )}
          {plan.limitations.map((l, i) => (
            <li key={i}>{l}</li>
          ))}
        </ul>
      ),
    },
    {
      title: "Expiry",
      children: (
        <p className="text-fg-muted">
          This approval applies to exactly this plan and expires in about{" "}
          {minutes} {minutes === 1 ? "minute" : "minutes"}.
        </p>
      ),
    },
  );
  return (
    <ApprovalLayout
      open
      onOpenChange={(o) => !o && !busy && onClose()}
      title={`${summary.action}: review and approve`}
      description="Nothing has been changed yet. Approving starts the changes on the server."
      sections={sections}
      technicalDetails={
        <>
          <span className="text-fg-muted">
            Pinned server host key (SHA-256)
          </span>
          <Mono>{t.hostKeySha256}</Mono>
          <span className="text-fg-muted">Plan digest (SHA-256)</span>
          <Mono>{dto.digest}</Mono>
          <span className="text-fg-muted">Plan id</span>
          <Mono>{dto.planId}</Mono>
        </>
      }
      approveLabel="Approve and start"
      busyLabel="Starting…"
      busy={busy}
      approveDisabled={!connected}
      onApprove={() => void approve()}
      error={error}
    />
  );
}
