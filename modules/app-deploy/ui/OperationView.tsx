import { useCallback, useEffect, useState } from "react";
import {
  appsApi,
  onOperationUpdated,
  provisioningApi,
  toIpcError,
  type AppSummaryDto,
  type CheckResult,
  type OperationDetailDto,
} from "@ossiframe/client";
import {
  AssistButton,
  Button,
  ErrorState,
  LoadingState,
  Notice,
  OperationHeader,
  PageLink,
  Section,
  StepList,
  StepOutput,
  VerificationTable,
  errorMessage,
  localTime,
  type StepItem,
  type VerificationRow,
} from "@ossiframe/ui";
import { operationStateInfo, toStepStatus } from "./parts";
import { setView } from "./store";
const POLL_MS = 3000;
/** "12 s" or "3 m 4 s". Empty when either time is missing or unreadable. */
function span(start: string | null, end: string | null): string {
  if (!start || !end) return "";
  const secs = Math.round((new Date(end).getTime() - new Date(start).getTime()) / 1000);
  if (!Number.isFinite(secs) || secs < 0) return "";
  return secs < 60 ? `${secs} s` : `${Math.floor(secs / 60)} m ${secs % 60} s`;
}
const CHECK_STATUS: Record<CheckResult["status"], VerificationRow["status"]> = {
  pass: "passed",
  fail: "failed",
  warn: "warning",
  skipped: "skipped",
};
/** Progress of a started operation. Polling is the source of truth; the event only makes it faster. */
export function OperationView({
  serverId,
  operationId,
  slug,
  appId,
  returnToList = false,
}: {
  serverId: string;
  operationId: string;
  slug: string;
  appId: string | null;
  returnToList?: boolean;
}) {
  const [op, setOp] = useState<OperationDetailDto | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [app, setApp] = useState<AppSummaryDto | null>(null);
  const [cancelling, setCancelling] = useState(false);
  const [picked, setPicked] = useState<number | null>(null);
  const refresh = useCallback(async () => {
    try {
      setOp(await provisioningApi.getOperation(operationId));
      setError(null);
    } catch (e) {
      setError(errorMessage(toIpcError(e)));
    }
  }, [operationId]);
  const state = op?.state;
  const active = state === undefined || state === "pending" || state === "running" || state === "verifying";
  useEffect(() => {
    provisioningApi.getOperation(operationId).then(setOp, (e: unknown) => setError(errorMessage(toIpcError(e))));
    let unlisten: (() => void) | null = null;
    let gone = false;
    onOperationUpdated((e) => e.operationId === operationId && void refresh()).then(
      (u) => (gone ? u() : (unlisten = u)),
      () => undefined, // No Tauri runtime. Polling still works.
    );
    return () => {
      gone = true;
      unlisten?.();
    };
  }, [operationId, refresh]);
  useEffect(() => {
    if (!active) return;
    const t = setInterval(() => void refresh(), POLL_MS);
    return () => clearInterval(t);
  }, [active, refresh]);
  // When the operation ends, find the application so the user can continue with it.
  useEffect(() => {
    if (active) return;
    appsApi.list(serverId).then(
      (list) => setApp(list.find((a) => a.id === appId || a.slug === slug) ?? null),
      () => undefined,
    );
  }, [active, serverId, appId, slug]);
  // A finished removal has nothing left to open, so go back to the list.
  useEffect(() => {
    if (returnToList && state === "succeeded") setView(serverId, { kind: "list" });
  }, [returnToList, state, serverId]);
  async function cancel() {
    setCancelling(true);
    try {
      await provisioningApi.cancel(operationId);
      await refresh();
    } catch (e) {
      setError(errorMessage(toIpcError(e)));
    }
    setCancelling(false);
  }
  const back = () => setView(serverId, { kind: "list" });
  const open = () => app && setView(serverId, { kind: "detail", appId: app.id });
  if (!op) {
    return (
      <div className="flex max-w-3xl flex-col gap-4">
        <h2 className="text-section font-semibold text-fg">Progress: {slug}</h2>
        {error ? <ErrorState title="Could not load the operation" message={error} onRetry={() => void refresh()} /> : <LoadingState label="Loading…" />}
        <div>
          <Button variant="secondary" onClick={back}>
            Back to applications
          </Button>
        </div>
      </div>
    );
  }
  const info = operationStateInfo(op.state);
  const showOutput = (s: OperationDetailDto["steps"][number]) => Boolean(s.output) && (s.status === "failed" || s.exitCode !== 0);
  const steps: StepItem[] = op.steps.map((s) => ({
    id: String(s.idx),
    title: s.title,
    status: toStepStatus(s.status),
    exitCode: s.exitCode,
    duration: span(s.startedAt, s.finishedAt),
  }));
  const selected = op.steps.find((s) => s.idx === picked) ?? op.steps.find((s) => s.status === "failed") ?? null;
  const rows: VerificationRow[] = (op.verification?.checks ?? []).map((c) => ({
    id: `${c.component}:${c.id}`,
    component: c.component,
    check: c.title,
    essential: c.essential,
    status: CHECK_STATUS[c.status],
    detail: c.detail,
  }));
  const actions = (
    <>
      {active && !op.cancelRequested && (
        <Button variant="secondary" size="sm" disabled={cancelling} onClick={() => void cancel()}>
          Cancel after current step
        </Button>
      )}
      {!active && app && <Button onClick={open}>{app.state === "awaiting-deploy" ? "Continue: deploy setup" : "Open application"}</Button>}
      {!active && (
        <Button variant="secondary" onClick={back}>
          Back to applications
        </Button>
      )}
      {!active && (op.state === "failed" || op.state === "unknownOutcome") && (
        <AssistButton serverId={serverId} context={{ kind: "operation", operationId }} label={`Operation for ${slug}`}>
          Diagnose failure
        </AssistButton>
      )}
    </>
  );
  return (
    <div className="flex max-w-3xl flex-col gap-5">
      <OperationHeader
        title={`Progress: ${slug}`}
        state={info.label}
        stateTone={info.tone}
        created={localTime(op.createdAt)}
        started={op.startedAt ? localTime(op.startedAt) : undefined}
        finished={op.finishedAt ? localTime(op.finishedAt) : undefined}
        duration={span(op.startedAt, op.finishedAt)}
        actions={actions}
      />
      {error && <Notice tone="error">{error}</Notice>}
      {op.error && <Notice tone="error">{op.error}</Notice>}
      {active && (
        <p className="text-body text-fg-muted">
          This can take a few minutes. You can switch tabs; the operation keeps running.
          {op.cancelRequested && <span className="ml-2 text-warn">Cancel requested. Waiting for the current step.</span>}
        </p>
      )}
      {op.state === "succeeded" && <Notice tone="info">Done. The server was changed as approved and verified.</Notice>}
      {op.state === "failed" && (
        <Notice tone="warn">
          The operation failed. There is no automatic rollback, so what already happened stays in place. Check the failed step below.
        </Notice>
      )}
      {op.state === "unknownOutcome" && (
        <Notice tone="warn">
          Ossiframe lost track of this operation and did not retry it. It may still be running on the server. Open{" "}
          <PageLink to="ubuntu-provisioning/operation">Provisioning → Operation</PageLink> to use Reconcile, or choose "Mark resolved"
          after you inspect the server. Deploys stay blocked until it is resolved.
        </Notice>
      )}
      <Section title="Steps">
        <StepList
          steps={steps}
          selectedId={selected ? String(selected.idx) : null}
          onSelect={(id) => setPicked(Number(id))}
          empty="No steps recorded yet."
        />
        {selected && (
          <StepOutput
            title={`Step ${selected.idx + 1}: ${selected.title}`}
            output={showOutput(selected) ? (selected.output ?? "") : ""}
            empty="No output is shown for this step. Output is shown for steps that did not succeed."
          />
        )}
        <p className="text-label text-fg-muted">Output is shown for steps that did not succeed. It is bounded and redacted.</p>
      </Section>
      {rows.length > 0 && (
        <Section title="Verification">
          <VerificationTable rows={rows} />
        </Section>
      )}
    </div>
  );
}
