import { useEffect, useState } from "react";
import { Button, DataTable, Dialog, EmptyState, KeyValue, Metric, Mono, Notice, PageLink, Section, Toolbar, errorMessage } from "@ossiframe/ui";
import { ApproveDialog } from "./ApproveDialog";
import { Bullets, mb } from "./parts";
import { approvePlan, clearError, discardPlan, releaseStaleLock, useServerEntry } from "./store";

function useNow(intervalMs: number): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), intervalMs);
    return () => clearInterval(t);
  }, [intervalMs]);
  return now;
}

function remaining(secs: number): string {
  const s = Math.max(0, Math.floor(secs));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

export function PlanPage({ serverId, connected }: { serverId: string; connected: boolean }) {
  const entry = useServerEntry(serverId);
  const now = useNow(1000);
  const [reviewing, setReviewing] = useState(false);
  const [releasing, setReleasing] = useState(false);
  const stored = entry.plan;
  const busyApprove = entry.busy === "approve";
  const err = entry.error;
  const lockBusy = err?.kind === "plan" && err.reason === "busy";

  if (!stored) {
    return (
      <div className="flex flex-col gap-4">
        {err && <Notice tone="error">{errorMessage(err)}</Notice>}
        {lockBusy && <StaleLock onRelease={() => setReleasing(true)} />}
        <EmptyState
          title="There is no plan to review"
          description={
            <>
              Choose what to add on{" "}
              <PageLink to="ubuntu-provisioning/software" fallback="the Software tab">
                the Software tab
              </PageLink>{" "}
              and select Review install plan. A plan expires after a few minutes and can be approved once.
            </>
          }
        />
        {releasing && <ReleaseDialog serverId={serverId} onClose={() => setReleasing(false)} />}
      </div>
    );
  }

  const { dto } = stored;
  const { plan } = dto;
  const left = dto.expiresInSecs - (now - stored.receivedAt) / 1000;
  const expired = left <= 0;

  return (
    <div className="flex flex-col gap-5">
      {err && <Notice tone="error">{errorMessage(err)}</Notice>}
      {lockBusy && <StaleLock onRelease={() => setReleasing(true)} />}
      {expired ? (
        <Notice tone="warn">This plan expired and nothing was changed. Create a new one on{" "}
          <PageLink to="ubuntu-provisioning/software" fallback="the Software tab">
            the Software tab
          </PageLink>
          .
        </Notice>
      ) : (
        <Notice tone="info">
          Nothing has been changed yet. This plan expires in <span className="tabular-nums">{remaining(left)}</span>.
        </Notice>
      )}
      {dto.warnings.map((w) => (
        <Notice key={w.id} tone="warn">
          {w.message}
        </Notice>
      ))}

      <Section title="Target">
        <KeyValue
          rows={[
            ["Server", `${plan.target.name} (${plan.target.user}@${plan.target.host}:${plan.target.port})`],
            ["Operating system", plan.os],
            ["Components", plan.components.join(", ") || "none"],
            ["Already installed", plan.alreadyPresent.join(", ") || "none"],
          ]}
        />
      </Section>

      <Section title={`Packages to install (${plan.packages.length})`}>
        {plan.packages.length === 0 ? (
          <p className="text-body text-fg-muted">Nothing to install. Approving only checks that the selected components work.</p>
        ) : (
          <>
            <p className="font-mono text-label break-words text-fg">{plan.packages.map((p) => p.name).join(" ")}</p>
            <p className="text-label text-fg-muted">APT may install additional dependencies that are not listed here.</p>
          </>
        )}
      </Section>

      <Section title="Expected service changes">
        {plan.services.length === 0 ? (
          <p className="text-body text-fg-muted">None listed.</p>
        ) : (
          <DataTable
            label="Expected service changes"
            rows={plan.services}
            rowKey={(s) => s.unit}
            columns={[
              { key: "unit", header: "Service", cell: (s) => <Mono>{s.unit}</Mono> },
              { key: "effect", header: "Effect", cell: (s) => s.effect },
            ]}
          />
        )}
      </Section>

      <Section title="Steps">
        {plan.steps.length === 0 ? (
          <p className="text-body text-fg-muted">No steps. Verification only.</p>
        ) : (
          <DataTable
            label="Steps"
            rows={plan.steps.map((s, i) => ({ n: i + 1, id: s.id, title: s.title }))}
            rowKey={(s) => s.id}
            columns={[
              { key: "n", header: "#", className: "w-10 text-fg-muted tabular-nums", cell: (s) => s.n },
              { key: "title", header: "Step", cell: (s) => s.title },
            ]}
          />
        )}
      </Section>

      <Section title="Privileges and resources">
        {plan.privileges.length === 0 ? (
          <p className="text-body text-fg-muted">No command runs as root.</p>
        ) : (
          <Bullets items={plan.privileges} />
        )}
        <div className="flex flex-wrap gap-x-10 gap-y-3">
          <Metric label="Disk needed (about)" value={mb(plan.resources.diskMbNeeded)} />
          <Metric label="Memory (at least)" value={mb(plan.resources.memMbMin)} />
        </div>
      </Section>

      <Section title="Limitations">
        {plan.limitations.length === 0 ? (
          <p className="text-body text-fg-muted">Nothing is installed, so there is nothing to roll back.</p>
        ) : (
          <Bullets items={plan.limitations} />
        )}
      </Section>

      <details className="rounded-md border border-border text-body">
        <summary className="cursor-pointer px-3 py-1.5 text-label font-medium text-fg-muted hover:text-fg">Technical details</summary>
        <div className="flex flex-col gap-1 border-t border-border px-3 py-2">
          <span className="text-label text-fg-muted">Plan digest (SHA-256)</span>
          <Mono>{dto.digest}</Mono>
          <span className="text-label text-fg-muted">Plan id</span>
          <Mono>{dto.planId}</Mono>
        </div>
      </details>
      <Toolbar>
        <Button disabled={!connected || expired || busyApprove} onClick={() => setReviewing(true)}>
          Review and approve…
        </Button>
        <Button variant="secondary" disabled={busyApprove} onClick={() => discardPlan(serverId)}>
          Discard plan
        </Button>
        {!connected && <span className="text-body text-fg-muted">Connect to approve.</span>}
      </Toolbar>

      {reviewing && !expired && (
        <ApproveDialog
          dto={dto}
          busy={busyApprove}
          onCancel={() => {
            setReviewing(false);
            clearError(serverId);
          }}
          onApprove={() => void approvePlan(serverId).then((ok) => ok && setReviewing(false))}
        />
      )}
      {releasing && <ReleaseDialog serverId={serverId} onClose={() => setReleasing(false)} />}
    </div>
  );
}

function StaleLock({ onRelease }: { onRelease: () => void }) {
  return (
    <div className="flex flex-wrap items-center gap-3">
      <span className="text-body text-fg-muted">
        If the holder above is an Ossiframe operation that no longer exists, the lock may be stale.
      </span>
      <Button size="sm" variant="secondary" onClick={onRelease}>
        Release stale lock…
      </Button>
    </div>
  );
}

function ReleaseDialog({ serverId, onClose }: { serverId: string; onClose: () => void }) {
  const [busy, setBusy] = useState(false);
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && !busy && onClose()}
      title="Release stale lock"
      description="Only release the lock after you checked that no other Ossiframe installation is using this server."
      footer={
        <>
          <Button variant="secondary" onClick={onClose} disabled={busy}>
            Cancel
          </Button>
          <Button
            variant="danger"
            disabled={busy}
            onClick={() => {
              setBusy(true);
              void releaseStaleLock(serverId).then((ok) => {
                setBusy(false);
                if (ok) onClose();
              });
            }}
          >
            Release lock
          </Button>
        </>
      }
    >
      <p className="text-body text-fg">
        The app checks the server first and refuses to release the lock while an Ossiframe step unit, an apt or dpkg process or a
        held package lock file exists. The decision and the evidence are recorded.
      </p>
    </Dialog>
  );
}
