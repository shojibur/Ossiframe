import { useState } from "react";
import { appsApi, toIpcError, type AppDto, type ReleaseDto } from "@ossiframe/client";
import { Button, DataTable, EmptyState, Mono, Notice, StatusBadge, errorMessage, type Tone } from "@ossiframe/ui";
import type { Review } from "./AppDetail";
import type { PlanSummary } from "./ApprovePlanDialog";
import { Section, releaseTime } from "./parts";

const STATUS: Record<string, [Tone, string]> = {
  pending: ["busy", "In progress"],
  deployed: ["ok", "Deployed"],
  failed: ["error", "Failed"],
  rolledBackFrom: ["neutral", "Rolled back from"],
  rolledBackTo: ["ok", "Rolled back to"],
};

/** A release that went live before and is not the current one can be switched back to. */
function eligible(r: ReleaseDto, currentId: string | null): boolean {
  return r.id !== currentId && (r.status === "deployed" || r.status === "rolledBackTo");
}

const newestFirst = (a: ReleaseDto, b: ReleaseDto) => b.id.localeCompare(a.id);

/** The newest release that can be rolled back to, if any. */
export function previousRelease(releases: ReleaseDto[], currentId: string | null): ReleaseDto | null {
  return [...releases].sort(newestFirst).find((r) => eligible(r, currentId)) ?? null;
}

export function rollbackSummary(app: AppDto, release: ReleaseDto): PlanSummary {
  return {
    action: "Roll back",
    slug: app.slug,
    appId: app.id,
    rows: [
      ["Domain", app.domain],
      ["Roll back to", `${release.id}${release.commitSha ? ` (commit ${release.commitSha.slice(0, 7)})` : ""}`],
      ["Database", "Not changed. Rolling back does not undo database migrations."],
    ],
    creates: [],
    database: false,
  };
}

export function ReleasesTab({
  app,
  releases,
  connected,
  onReview,
}: {
  app: AppDto;
  releases: ReleaseDto[];
  connected: boolean;
  onReview: Review;
}) {
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const currentId = app.currentRelease?.id ?? null;

  async function rollback(r: ReleaseDto) {
    setBusy(r.id);
    setError(null);
    try {
      onReview(await appsApi.rollbackPlan(app.id, r.id), rollbackSummary(app, r));
    } catch (e) {
      setError(errorMessage(toIpcError(e)));
    }
    setBusy(null);
  }

  const sorted = [...releases].sort(newestFirst);
  return (
    <Section title="Releases" aside={releases.length > 0 ? <span className="tabular-nums">{releases.length}</span> : undefined}>
      {error && <Notice tone="error">{error}</Notice>}
      {!connected && releases.some((r) => eligible(r, currentId)) && (
        <p className="text-label text-fg-muted">Connect to the server to roll back.</p>
      )}
      {releases.length === 0 ? (
        <EmptyState title="No releases yet" description="Each deploy creates one, and the last few are kept for rollback." />
      ) : (
        <DataTable
          label="Releases"
          rows={sorted}
          rowKey={(r) => r.id}
          columns={[
            {
              key: "release",
              header: "Release",
              cell: (r) => (
                <span className="flex flex-wrap items-center gap-2">
                  <Mono>{r.id}</Mono>
                  {r.id === currentId && <StatusBadge tone="ok">Current</StatusBadge>}
                </span>
              ),
            },
            {
              key: "status",
              header: "Status",
              cell: (r) => {
                const [tone, label] = STATUS[r.status] ?? ["neutral" as Tone, r.status];
                return <StatusBadge tone={tone}>{label}</StatusBadge>;
              },
            },
            { key: "deployed", header: "Deployed", cell: (r) => <span className="text-fg-muted">{releaseTime(r.id)}</span> },
            { key: "branch", header: "Branch", cell: (r) => r.branch },
            { key: "commit", header: "Commit", cell: (r) => (r.commitSha ? <Mono className="select-text">{r.commitSha.slice(0, 7)}</Mono> : "unknown") },
            {
              key: "action",
              header: <span className="sr-only">Actions</span>,
              align: "right",
              cell: (r) =>
                eligible(r, currentId) ? (
                  <Button size="sm" variant="secondary" disabled={!connected || busy !== null} onClick={() => void rollback(r)}>
                    {busy === r.id ? "Preparing plan…" : "Roll back to this release"}
                  </Button>
                ) : null,
            },
          ]}
        />
      )}
      <p className="text-label text-fg-muted">Rolling back switches the site to an earlier release. It does not undo database changes.</p>
    </Section>
  );
}
