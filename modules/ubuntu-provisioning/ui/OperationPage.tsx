import { useEffect, useState } from "react";
import {
  provisioningApi,
  toIpcError,
  type CheckResult,
  type EvidenceReport,
  type OperationDetailDto,
  type StepDto,
  type VerificationDoc,
} from "@ossiframe/client";
import {
  AssistButton,
  Button,
  ConfirmDialog,
  EmptyState,
  ErrorState,
  KeyValue,
  LoadingState,
  Notice,
  OperationHeader,
  Section,
  Status,
  StepList,
  StepOutput,
  VerificationTable,
  errorMessage,
  localTime,
  type StepItem,
  type StepStatus,
  type VerificationRow,
} from "@ossiframe/ui";
import { STATE } from "./parts";
import {
  cancelOperation,
  ensureOperation,
  refreshOperation,
  useServerEntry,
} from "./store";

const POLL_MS = 3000;

export function OperationPage({
  serverId,
  connected,
}: {
  serverId: string;
  connected: boolean;
}) {
  const entry = useServerEntry(serverId);
  const op = entry.operation;
  const id = entry.operationId;
  const state = op?.state;
  const polling =
    state === "pending" || state === "running" || state === "verifying";

  useEffect(() => {
    void ensureOperation(serverId);
  }, [serverId]);

  // Polling is the source of truth. The operation-updated event only makes it faster.
  useEffect(() => {
    if (!id || !polling) return;
    const t = setInterval(() => void refreshOperation(id), POLL_MS);
    return () => clearInterval(t);
  }, [id, polling]);

  if (!op) {
    return (
      <div className="flex flex-col gap-3">
        {entry.error && (
          <ErrorState
            title="Could not load the operation"
            message={errorMessage(entry.error)}
          />
        )}
        {!entry.error &&
          (id ? (
            <LoadingState label="Loading operation…" />
          ) : (
            <EmptyState
              title="No operation yet"
              description="After you approve a plan, its progress appears here."
            />
          ))}
      </div>
    );
  }

  const [tone, label] = STATE[op.state];

  return (
    <div className="flex flex-col gap-5">
      {entry.error && <Notice tone="error">{errorMessage(entry.error)}</Notice>}
      <OperationHeader
        title="Operation"
        state={label}
        stateTone={tone}
        created={localTime(op.createdAt)}
        started={op.startedAt ? localTime(op.startedAt) : "not started"}
        finished={op.finishedAt ? localTime(op.finishedAt) : "not finished"}
        actions={
          <>
            {(op.state === "failed" || op.state === "unknownOutcome") && (
              <AssistButton
                serverId={serverId}
                context={{ kind: "operation", operationId: op.id }}
                label="This operation"
              >
                Diagnose failure
              </AssistButton>
            )}
            {polling && !op.cancelRequested && (
              <Button
                variant="secondary"
                onClick={() => void cancelOperation(serverId, op.id)}
              >
                Cancel after current step
              </Button>
            )}
          </>
        }
      />
      <KeyValue
        rows={[
          [
            "Server",
            `${op.server.name} (${op.server.user}@${op.server.host}:${op.server.port})`,
          ],
          ["Components", op.plan?.components.join(", ") ?? "unknown"],
        ]}
      />
      {op.error && <Notice tone="error">{op.error}</Notice>}
      {polling && op.cancelRequested && (
        <Notice tone="warn">
          Cancel requested, waiting for the current step to finish. A running
          package step is not interrupted.
        </Notice>
      )}
      {op.state === "unknownOutcome" && (
        <UnknownOutcome op={op} connected={connected} />
      )}
      <Steps steps={op.steps} />
      {op.verification && <Verification doc={op.verification} />}
      {!op.verification &&
        (op.state === "verifying" || op.state === "running") && (
          <p className="text-body text-fg-muted">
            Verification runs after all steps finish.
          </p>
        )}
      {op.resolution && (
        <Section
          title="Closed by you after inspection"
          aside={localTime(op.resolution.decidedAt)}
        >
          <p className="text-body text-fg">{op.resolution.decision}</p>
          <Evidence report={op.resolution.evidence} />
        </Section>
      )}
    </div>
  );
}

const STEP_STATUS: Record<string, StepStatus> = {
  pending: "pending",
  running: "running",
  succeeded: "succeeded",
  failed: "failed",
  skipped: "skipped",
  cancelled: "cancelled",
  unknown: "unknown",
};

function stepSeconds(s: StepDto): string | undefined {
  if (!s.startedAt || !s.finishedAt) return undefined;
  const ms = new Date(s.finishedAt).getTime() - new Date(s.startedAt).getTime();
  if (!Number.isFinite(ms) || ms < 0) return undefined;
  return `${(ms / 1000).toFixed(1)} s`;
}

function Steps({ steps }: { steps: StepDto[] }) {
  const [picked, setPicked] = useState<string | null>(null);
  const items: StepItem[] = steps.map((s) => ({
    id: String(s.idx),
    title: s.title,
    status: STEP_STATUS[s.status] ?? "pending",
    exitCode: s.exitCode,
    duration: stepSeconds(s),
  }));
  // Default to the step that needs attention, else the last one.
  const attention = items.find(
    (i) =>
      i.status === "running" || i.status === "failed" || i.status === "unknown",
  );
  const selectedId =
    picked ?? attention?.id ?? items[items.length - 1]?.id ?? null;
  const selected = steps.find((s) => String(s.idx) === selectedId);
  return (
    <Section title="Steps">
      <StepList
        steps={items}
        selectedId={selectedId}
        onSelect={setPicked}
        empty="No install steps. This operation only checked the components."
      />
      {selected && (
        <StepOutput
          title={`${selected.idx + 1}. ${selected.title}`}
          output={selected.output ?? ""}
          empty="No output recorded yet."
          maxHeight={256}
          note="Logs are bounded, redacted best effort and shown as plain text. They are not a full transcript."
        />
      )}
    </Section>
  );
}

const CHECK_STATUS: Record<CheckResult["status"], VerificationRow["status"]> = {
  pass: "passed",
  fail: "failed",
  warn: "warning",
  skipped: "skipped",
};

function Verification({ doc }: { doc: VerificationDoc }) {
  const components = [
    ...new Set([
      ...doc.verdicts.map((v) => v.component),
      ...doc.checks.map((c) => c.component),
    ]),
  ];
  return (
    <Section title="Verification">
      <ul
        aria-label="Component verdicts"
        className="flex flex-wrap gap-x-6 gap-y-1 text-body"
      >
        {components.map((comp) => {
          const verified =
            doc.verdicts.find((v) => v.component === comp)?.verified === true;
          return (
            <li key={comp} className="flex items-center gap-2">
              <span className="font-medium text-fg">{comp}</span>
              <Status tone={verified ? "ok" : "error"}>
                {verified ? "Verified" : "Not verified"}
              </Status>
            </li>
          );
        })}
      </ul>
      <VerificationTable
        label="Verification checks"
        rows={components.flatMap((comp) =>
          doc.checks
            .filter((c) => c.component === comp)
            .map<VerificationRow>((c) => ({
              id: `${comp}:${c.id}`,
              component: comp,
              check: c.title,
              essential: c.essential,
              status: CHECK_STATUS[c.status] ?? "unknown",
              detail: c.detail,
            })),
        )}
      />
      <p className="text-label text-fg-muted">
        A component counts as verified only when every essential check passes.
        Optional checks only add information.
      </p>
    </Section>
  );
}

function Evidence({ report }: { report: EvidenceReport }) {
  if (report.items.length === 0)
    return (
      <p className="text-body text-fg-muted">No evidence was collected.</p>
    );
  return (
    <dl className="grid grid-cols-[minmax(140px,max-content)_1fr] gap-x-6 gap-y-1 text-body">
      {report.items.map((i, n) => (
        <div key={n} className="contents">
          <dt className="text-fg-muted">{i.label}</dt>
          <dd className="font-mono text-label break-words text-fg">
            {i.value}
          </dd>
        </div>
      ))}
    </dl>
  );
}

function UnknownOutcome({
  op,
  connected,
}: {
  op: OperationDetailDto;
  connected: boolean;
}) {
  const [busy, setBusy] = useState<"reconcile" | "resolve" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [summary, setSummary] = useState<{
    text: string;
    evidence: EvidenceReport;
  } | null>(null);
  const [confirm, setConfirm] = useState(false);
  const isApp = op.kind === "app-deploy";

  async function reconcile() {
    setBusy("reconcile");
    setError(null);
    try {
      const r = await provisioningApi.reconcile(op.id);
      setSummary({ text: r.summary, evidence: r.evidence });
      await refreshOperation(op.id);
    } catch (e) {
      setError(errorMessage(toIpcError(e)));
    }
    setBusy(null);
  }

  async function resolve() {
    setBusy("resolve");
    setError(null);
    try {
      const r = await provisioningApi.markResolved(op.id);
      setSummary({
        text: "The operation was closed as failed after your inspection. Nothing was retried or repaired.",
        evidence: r.evidence,
      });
      setConfirm(false);
      await refreshOperation(op.id);
    } catch (e) {
      setConfirm(false);
      setError(errorMessage(toIpcError(e)));
    }
    setBusy(null);
  }

  return (
    <Section title="Outcome unknown">
      <Notice tone="warn">
        {isApp ? (
          <>
            Ossiframe lost track of this operation, so the deployment may still
            be running or may have partly changed the app. Nothing is retried
            automatically. Reconcile checks the app&apos;s current release, site
            and pool and reports what it can prove. If it cannot decide, inspect
            the server yourself, then close the operation.
          </>
        ) : (
          <>
            Ossiframe lost track of this operation, so a package command may
            still be running or may have stopped part way. Nothing is retried
            automatically. Reconcile reads the server and reports what it can
            prove. If it cannot decide, inspect the server yourself (for example{" "}
            <span className="font-mono">dpkg --audit</span> and running apt
            processes), then close the operation.
          </>
        )}
      </Notice>
      {error && <Notice tone="error">{error}</Notice>}
      <div className="flex flex-wrap items-center gap-2">
        <Button
          disabled={!connected || busy !== null}
          onClick={() => void reconcile()}
        >
          {busy === "reconcile" ? "Reconciling…" : "Reconcile"}
        </Button>
        <Button
          variant="secondary"
          disabled={!connected || busy !== null}
          onClick={() => setConfirm(true)}
        >
          Mark resolved after inspection…
        </Button>
        {!connected && (
          <span className="text-body text-fg-muted">
            Connect to the server to reconcile or close.
          </span>
        )}
      </div>
      {summary && (
        <div className="flex flex-col gap-2">
          <p className="text-body text-fg">{summary.text}</p>
          <Evidence report={summary.evidence} />
        </div>
      )}
      {confirm && (
        <ConfirmDialog
          open
          onOpenChange={(o) => !o && busy === null && setConfirm(false)}
          title="Mark resolved after inspection"
          description="This closes the operation as failed so the server can be used again. It does not repair or retry anything."
          destructive
          busy={busy !== null}
          confirmLabel={busy === "resolve" ? "Checking…" : "Mark resolved"}
          onConfirm={() => void resolve()}
        >
          <div className="flex flex-col gap-2 text-body text-fg">
            <p>
              Server: {op.server.name} ({op.server.user}@{op.server.host}:
              {op.server.port})
            </p>
            <p>
              {isApp
                ? "The app collects its own fresh evidence first. "
                : "The app collects its own fresh evidence first. It refuses if an apt or dpkg process is running, a package lock is held or an Ossiframe step unit is still active. "}
              Your decision and the evidence are recorded in the operation
              history.
            </p>
          </div>
        </ConfirmDialog>
      )}
    </Section>
  );
}
