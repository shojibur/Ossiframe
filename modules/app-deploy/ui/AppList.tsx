import { useCallback, useEffect, useState } from "react";
import { appsApi, toIpcError, type AppSummaryDto } from "@ossiframe/client";
import { Badge, Button, DataTable, EmptyState, ErrorState, LoadingState, errorMessage, type Column } from "@ossiframe/ui";
import { AppStateBadge, TYPE_LABEL, releaseTime } from "./parts";
import { setView } from "./store";

const DISCONNECTED_HINT = "Connect to create or deploy";

export function AppList({ serverId, connected }: { serverId: string; connected: boolean }) {
  const [apps, setApps] = useState<AppSummaryDto[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const load = useCallback(() => {
    appsApi.list(serverId).then(
      (l) => {
        setApps(l);
        setError(null);
      },
      (e: unknown) => setError(errorMessage(toIpcError(e))),
    );
  }, [serverId]);
  useEffect(load, [load]);
  const create = () => setView(serverId, { kind: "create" });
  const newButton = (
    <span title={connected ? undefined : DISCONNECTED_HINT} className="inline-flex">
      <Button disabled={!connected} onClick={create}>
        New application
      </Button>
    </span>
  );
  const columns: Column<AppSummaryDto>[] = [
    {
      key: "app",
      header: "Application",
      cell: (a) => (
        <span className="flex items-center gap-2">
          <span className="font-medium text-fg">{a.slug}</span>
          <Badge>{TYPE_LABEL[a.appType] ?? a.appType}</Badge>
        </span>
      ),
    },
    { key: "domain", header: "Domain", cell: (a) => <span className="font-mono text-label break-all">{a.domain}</span> },
    { key: "state", header: "State", cell: (a) => <AppStateBadge state={a.state} /> },
    {
      key: "release",
      header: "Current release",
      cell: (a) => (a.currentReleaseId ? <span className="font-mono text-label">{a.currentReleaseId}</span> : <span className="text-fg-muted">None</span>),
    },
    { key: "deploy", header: "Last deploy", cell: (a) => <span className="text-fg-muted">{releaseTime(a.currentReleaseId)}</span> },
  ];
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex min-w-0 flex-wrap items-baseline gap-x-3 gap-y-0.5">
          <h2 className="text-title font-semibold text-fg">
            Applications
            {apps && <span className="ml-2 font-normal text-fg-muted tabular-nums">{apps.length}</span>}
          </h2>
          <p className="text-body text-fg-muted">Laravel, PHP and static sites deployed from Git.</p>
        </div>
        <div className="flex items-center gap-3">
          {!connected && <span className="text-label text-fg-muted">{DISCONNECTED_HINT}</span>}
          {newButton}
        </div>
      </div>
      {error && <ErrorState title="Could not load applications" message={error} onRetry={load} />}
      {!apps && !error && <LoadingState label="Loading applications…" />}
      {apps && apps.length === 0 && (
        <EmptyState
          title="No applications on this server yet"
          description={
            <>
              <p>
                An application here is a Laravel, PHP or static site from a Git repository, deployed with your approval.
              </p>
              {!connected && <p className="text-label">{DISCONNECTED_HINT}.</p>}
            </>
          }
          action={newButton}
        />
      )}
      {apps && apps.length > 0 && (
        <DataTable
          label="Applications"
          columns={columns}
          rows={apps}
          rowKey={(a) => a.id}
          onRowClick={(a) => setView(serverId, { kind: "detail", appId: a.id })}
        />
      )}
    </div>
  );
}
