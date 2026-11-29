// Doctor Overview: key metrics, the assessment, then the system details.
import {
  AssistButton,
  Button,
  DataTable,
  EmptyState,
  KeyValue,
  StatTile,
  icons,
  Mono,
  Notice,
  PageLink,
  Section,
  SeverityBadge,
  Status,
  localTime,
  useWorkspaceNav,
  type StatusTone,
} from "@ossiframe/ui";
import {
  InventoryMetrics,
  SystemSection,
} from "../../linux-inventory/ui/Overview";
import { useServerEntry } from "../../linux-inventory/ui/info-store";
import { AUDIT_MODULE_ID, type CheckResult, type Severity } from "./audit-types";
import {
  allChecks,
  auditStepsOf,
  cancelScan,
  incompleteLabel,
  scanStatus,
  startScan,
  summarize,
  useScanEntry,
  useServerEndpoint,
} from "./scan-store";

const SEVERITIES: Severity[] = ["critical", "high", "medium", "low", "info"];
const SEVERITY_RANK: Record<Severity, number> = {
  critical: 0,
  high: 1,
  medium: 2,
  low: 3,
  info: 4,
};
const TOP_FINDINGS = 8;
const DIAGNOSTICS_PAGE = `${AUDIT_MODULE_ID}:diagnostics`;

const NA = <span className="text-fg-faint">n/a</span>;

function topFindings(checks: CheckResult[]): {
  all: CheckResult[];
  top: CheckResult[];
} {
  const all = checks
    .filter((c) => c.outcome === "finding")
    .sort(
      (a, b) =>
        SEVERITY_RANK[a.severity ?? "info"] -
        SEVERITY_RANK[b.severity ?? "info"],
    );
  return { all, top: all.slice(0, TOP_FINDINGS) };
}

function AssessmentSection({
  serverId,
  connected,
}: {
  serverId: string;
  connected: boolean;
}) {
  const endpoint = useServerEndpoint(serverId, connected);
  const entry = useScanEntry(serverId, endpoint ?? "");
  const running = entry.state === "running";
  const sum = summarize(entry);
  const status = scanStatus(entry);
  const incomplete = incompleteLabel(entry);
  const nav = useWorkspaceNav();
  const total = entry.steps.length;
  const index = entry.current ? entry.steps.indexOf(entry.current) + 1 : 0;
  const errorSteps = Object.entries(entry.stepErrors);
  const tone: StatusTone = running
    ? "busy"
    : status === "complete"
      ? sum.coverage.notAssessed > 0
        ? "warn"
        : "ok"
      : status === "incomplete"
        ? "warn"
        : "neutral";
  const notAssessed = sum.coverage.notAssessed;
  const statusWord = running
    ? "Running"
    : status === "complete"
      ? "Complete"
      : status === "incomplete"
        ? "Incomplete"
        : "Not run";
  // One statement: scan status and coverage together. Not assessed is never shown as passed.
  const statusText =
    !running && status !== null && notAssessed > 0
      ? `${statusWord} · ${notAssessed} ${notAssessed === 1 ? "check" : "checks"} not assessed`
      : statusWord;
  const { all, top } = topFindings(allChecks(entry));

  const aside = (
    <>
      {entry.scanId > 0 && !running && entry.finishedAt && (
        <span>Finished {localTime(entry.finishedAt)}</span>
      )}
      {running ? (
        <Button
          variant="secondary"
          size="sm"
          disabled={entry.cancelling}
          onClick={() => void cancelScan(serverId)}
        >
          {entry.cancelling ? "Cancelling…" : "Cancel"}
        </Button>
      ) : entry.scanId === 0 && connected ? null : (
        <Button
          disabled={!connected}
          onClick={() => void startScan(serverId)}
        >
          Run assessment
        </Button>
      )}
      {entry.scanId > 0 && !running && (
        <AssistButton
          serverId={serverId}
          context={{ kind: "auditReport", steps: auditStepsOf(entry) }}
          label="Assessment results"
        >
          Analyze with AI
        </AssistButton>
      )}
    </>
  );

  return (
    <Section title="Assessment" aside={aside}>
      <p className="text-label text-fg-muted">
        Read-only checks with predefined commands. Nothing on the server is
        changed. Results are kept in memory only.
      </p>
      {running && (
        <div role="status" className="text-body text-fg">
          {total > 0 ? `Step ${Math.max(index, 1)} of ${total}` : "Starting"}
          {entry.current ? `: ${entry.current}` : ""}
        </div>
      )}
      {entry.stale && (
        <Notice tone="warn">
          Results may be out of date: the server is not connected now
          {entry.staleAt
            ? ` (connection lost ${localTime(entry.staleAt)})`
            : ""}
          .
        </Notice>
      )}
      {incomplete && <Notice tone="warn">{incomplete}.</Notice>}
      {errorSteps.map(([step, message]) => (
        <Notice key={step} tone="error">
          Step {step} failed: {message}
        </Notice>
      ))}
      {entry.scanId === 0 ? (
        <EmptyState
          title="No assessment has run for this server yet"
          description={
            connected
              ? undefined
              : "Connect to the server to run an assessment."
          }
          action={
            connected ? (
              <Button
                disabled={running}
                onClick={() => void startScan(serverId)}
              >
                Run assessment
              </Button>
            ) : undefined
          }
        />
      ) : (
        <>
          <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
            <Status tone={tone}>{statusText}</Status>
          </div>
          <div
            className="flex flex-wrap items-center gap-x-5 gap-y-2"
            aria-label="Findings by severity"
            role="group"
          >
            {SEVERITIES.map((s) => (
              <span key={s} className="inline-flex items-center gap-2">
                <SeverityBadge severity={s} />
                <span className="text-section font-semibold text-fg tabular-nums">
                  {sum.severities[s]}
                </span>
              </span>
            ))}
          </div>
          <DataTable
            label="Top findings"
            rows={top}
            rowKey={(c) => `${c.ruleId}/${c.resource ?? ""}`}
            onRowClick={
              nav.canGoTo(DIAGNOSTICS_PAGE)
                ? () => nav.goTo(DIAGNOSTICS_PAGE)
                : undefined
            }
            empty="No findings were reported. Checks that were not assessed are not covered by this result."
            columns={[
              {
                key: "sev",
                header: "Severity",
                className: "w-28",
                cell: (c) =>
                  c.severity ? <SeverityBadge severity={c.severity} /> : NA,
              },
              { key: "title", header: "Finding", cell: (c) => c.title },
              {
                key: "res",
                header: "Resource",
                cell: (c) =>
                  c.resource ? (
                    <Mono className="break-words">{c.resource}</Mono>
                  ) : (
                    NA
                  ),
              },
              {
                key: "cat",
                header: "Category",
                className: "w-28 capitalize text-fg-muted",
                cell: (c) => c.category,
              },
            ]}
          />
          {all.length > 0 && (
            <p className="text-label text-fg-muted">
              {all.length > top.length
                ? `Showing the ${top.length} most severe of ${all.length} findings. `
                : ""}
              <PageLink to={DIAGNOSTICS_PAGE} fallback="Findings are listed on the Diagnostics page.">
                View all in Diagnostics
              </PageLink>
            </p>
          )}
          <KeyValue
            rows={[
              [
                "Coverage",
                `${sum.coverage.assessed} assessed, ${sum.coverage.notAssessed} not assessed, ${sum.coverage.notApplicable} not applicable`,
              ],
              [
                "Outcomes",
                `${sum.outcomes.passed} passed, ${sum.outcomes.finding} findings, ${sum.outcomes.unavailable} unavailable, ${sum.outcomes.incomplete} incomplete, ${sum.outcomes.error} errors`,
              ],
            ]}
          />
          <p className="text-label text-fg-muted">
            Coverage is separate from scan status. A finished scan can still
            leave checks not assessed, and having no findings does not mean the
            server is free of issues.
          </p>
        </>
      )}
    </Section>
  );
}

function FindingsMetric({
  serverId,
  connected,
}: {
  serverId: string;
  connected: boolean;
}) {
  const endpoint = useServerEndpoint(serverId, connected);
  const entry = useScanEntry(serverId, endpoint ?? "");
  if (entry.scanId === 0)
    return (
      <StatTile
        icon={<icons.ShieldCheck size={16} />}
        tone="warn"
        label="Findings"
        value={NA}
        sub="no assessment run"
      />
    );
  const sum = summarize(entry);
  const running = entry.state === "running";
  return (
    <StatTile
      icon={<icons.ShieldAlert size={16} />}
      tone={sum.severities.critical + sum.severities.high > 0 ? "danger" : "warn"}
      label="Findings"
      value={sum.outcomes.finding}
      sub={`${sum.severities.critical} critical, ${sum.severities.high} high${running ? " so far" : ""}`}
    />
  );
}

export function DoctorOverview({
  serverId,
  connected,
}: {
  serverId: string;
  connected: boolean;
}) {
  const inventory = useServerEntry(serverId);
  return (
    <div className="flex flex-col gap-5">
      <div className="grid grid-cols-[repeat(auto-fit,minmax(190px,1fr))] gap-3">
        {inventory.info ? (
          <InventoryMetrics info={inventory.info.info} />
        ) : null}
        <FindingsMetric serverId={serverId} connected={connected} />
      </div>
      <AssessmentSection serverId={serverId} connected={connected} />
      <SystemSection
        serverId={serverId}
        connected={connected}
        entry={inventory}
      />
    </div>
  );
}
