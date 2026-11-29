import { useCallback, useEffect, useMemo, useState } from "react";
import { appsApi, toIpcError, type AppSummaryDto } from "@ossiframe/client";
import {
  Badge,
  Button,
  DataTable,
  EmptyState,
  ErrorState,
  Input,
  LoadingState,
  Mono,
  Notice,
  Select,
  Toolbar,
  errorMessage,
  icons,
  type Column,
} from "@ossiframe/ui";
import { AppStateBadge, TYPE_LABEL, appStateLabel, releaseTime } from "./parts";
import { setView } from "./store";
const DISCONNECTED_HINT = "Connect to create or deploy";
const ALL = "all";
export function AppList({
  serverId,
  connected,
}: {
  serverId: string;
  connected: boolean;
}) {
  const [apps, setApps] = useState<AppSummaryDto[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [refreshing, setRefreshing] = useState(false);
  const [query, setQuery] = useState("");
  const [status, setStatus] = useState(ALL);
  const load = useCallback(() => {
    appsApi.list(serverId).then(
      (l) => {
        setApps(l);
        setError(null);
        setRefreshing(false);
      },
      (e: unknown) => {
        setError(errorMessage(toIpcError(e)));
        setRefreshing(false);
      },
    );
  }, [serverId]);
  useEffect(load, [load]);
  const refresh = () => {
    setRefreshing(true);
    load();
  };
  const create = () => setView(serverId, { kind: "create" });
  const states = useMemo(
    () => [...new Set((apps ?? []).map((a) => a.state))],
    [apps],
  );
  // A state that disappeared after a refresh no longer filters anything.
  const activeStatus = states.includes(status) ? status : ALL;
  const q = query.trim().toLowerCase();
  const filtering = q !== "" || activeStatus !== ALL;
  const shown = useMemo(
    () =>
      (apps ?? []).filter((a) => {
        if (activeStatus !== ALL && a.state !== activeStatus) return false;
        if (q === "") return true;
        const type = TYPE_LABEL[a.appType] ?? a.appType;
        return [a.slug, a.domain, type, a.appType].some((v) =>
          v.toLowerCase().includes(q),
        );
      }),
    [apps, activeStatus, q],
  );
  const clear = () => {
    setQuery("");
    setStatus(ALL);
  };
  const newButton = (
    <span
      title={connected ? undefined : DISCONNECTED_HINT}
      className="inline-flex"
    >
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
    {
      key: "domain",
      header: "Domain",
      cell: (a) => <Mono className="select-text break-normal">{a.domain}</Mono>,
    },
    {
      key: "state",
      header: "State",
      cell: (a) => <AppStateBadge state={a.state} />,
    },
    {
      key: "release",
      header: "Current release",
      cell: (a) =>
        a.currentReleaseId ? (
          <Mono className="select-text break-normal">{a.currentReleaseId}</Mono>
        ) : (
          <span className="text-fg-muted">None</span>
        ),
    },
    {
      key: "deploy",
      header: "Last deploy",
      cell: (a) => (
        <span className="text-fg-muted">{releaseTime(a.currentReleaseId)}</span>
      ),
    },
  ];
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex min-w-0 flex-wrap items-baseline gap-x-3 gap-y-0.5">
          <h2 className="text-title font-semibold text-fg">
            Applications
            {apps && (
              <span className="ml-2 font-normal text-fg-muted tabular-nums">
                {apps.length}
              </span>
            )}
          </h2>
          <p className="text-body text-fg-muted">
            Laravel, PHP and static sites deployed from Git.
          </p>
        </div>
        <div className="flex items-center gap-3">
          {!connected && (
            <span className="text-label text-fg-muted">
              {DISCONNECTED_HINT}
            </span>
          )}
          {newButton}
        </div>
      </div>
      {apps && apps.length > 0 && (
        <Toolbar aria-label="Filter applications">
          <div className="relative w-64 max-w-full">
            <icons.Search
              aria-hidden
              size={14}
              className="pointer-events-none absolute top-1/2 left-2 -translate-y-1/2 text-fg-muted"
            />
            <Input
              type="search"
              aria-label="Search applications"
              placeholder="Search name, domain or type"
              autoComplete="off"
              className="pl-7"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </div>
          <div className="w-44">
            <Select
              aria-label="Filter by state"
              value={activeStatus}
              onChange={(e) => setStatus(e.target.value)}
            >
              <option value={ALL}>All states</option>
              {states.map((s) => (
                <option key={s} value={s}>
                  {appStateLabel(s)}
                </option>
              ))}
            </Select>
          </div>
          <Button variant="secondary" disabled={refreshing} onClick={refresh}>
            <icons.RefreshCw
              aria-hidden
              size={14}
              className={refreshing ? "animate-spin" : undefined}
            />
            {refreshing ? "Refreshing…" : "Refresh"}
          </Button>
          {filtering && (
            <span
              role="status"
              className="text-label text-fg-muted tabular-nums"
            >
              {shown.length} of {apps.length}
            </span>
          )}
        </Toolbar>
      )}
      {error && apps && <Notice tone="error">{error}</Notice>}
      {error && !apps && (
        <ErrorState
          title="Could not load applications"
          message={error}
          onRetry={refresh}
        />
      )}
      {!apps && !error && <LoadingState label="Loading applications…" />}
      {apps && apps.length === 0 && (
        <EmptyState
          title="No applications on this server yet"
          description={
            <>
              <p>
                An application here is a Laravel, PHP or static site from a Git
                repository, deployed with your approval.
              </p>
              {!connected && <p className="text-label">{DISCONNECTED_HINT}.</p>}
            </>
          }
          action={newButton}
        />
      )}
      {apps && apps.length > 0 && shown.length === 0 && (
        <EmptyState
          title="No applications match"
          description="No application matches the search or the state filter."
          action={
            <Button variant="secondary" onClick={clear}>
              Clear filters
            </Button>
          }
        />
      )}
      {shown.length > 0 && (
        <DataTable
          label="Applications"
          columns={columns}
          rows={shown}
          rowKey={(a) => a.id}
          onRowClick={(a) => setView(serverId, { kind: "detail", appId: a.id })}
        />
      )}
    </div>
  );
}
