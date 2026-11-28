import type { ReactNode } from "react";
import { api, type DiskInfo, type ServerInfo } from "@ossiframe/client";
import {
  AssistButton,
  Button,
  DataTable,
  DisconnectedState,
  EmptyState,
  ErrorState,
  KeyValue,
  LoadingState,
  Metric,
  Mono,
  Notice,
  Section,
  UnavailableState,
  diskUsedPercent,
  duration,
  gib,
  kbToGib,
  localTime,
} from "@ossiframe/ui";
import { loadServerInfo, useServerEntry, type ServerEntry } from "./info-store";

function unavailable(info: ServerInfo, probes: string[]): ReactNode {
  const err = info.probeErrors.find((e) => probes.includes(e.probe));
  return (
    <span className="text-fg-muted italic" title={err?.message}>
      unavailable{err ? ` (${err.message})` : ""}
    </span>
  );
}

function pct(fs: DiskInfo): string {
  const p = diskUsedPercent(fs.usedBytes, fs.availableBytes);
  return p === null ? "n/a" : `${p}%`;
}

function swapText(info: ServerInfo): string | null {
  if (info.swapTotalKb === null) return null;
  if (info.swapTotalKb === 0) return "none configured";
  const free = info.swapFreeKb !== null ? kbToGib(info.swapFreeKb) : "unknown";
  return `${kbToGib(info.swapTotalKb)} total, ${free} free`;
}

function osText(info: ServerInfo): string | null {
  if (!info.os) return null;
  return (
    info.os.prettyName ??
    ([info.os.id, info.os.versionId].filter(Boolean).join(" ") || null)
  );
}

const NA = <span className="text-fg-faint">n/a</span>;

/** Key metrics from the inventory: uptime, CPU, memory, root filesystem. Renders `Metric`s for a grid parent. */
export function InventoryMetrics({ info }: { info: ServerInfo }) {
  const memUsedKb =
    info.memoryTotalKb !== null && info.memoryAvailableKb !== null
      ? info.memoryTotalKb - info.memoryAvailableKb
      : null;
  const fs = info.rootFs;
  return (
    <>
      <Metric
        label="Uptime"
        value={info.uptimeSeconds !== null ? duration(info.uptimeSeconds) : NA}
        sub={info.uptimeSeconds === null ? "unavailable" : undefined}
      />
      <Metric
        label="CPUs"
        value={info.cpuCount ?? NA}
        sub={
          info.cpuUsagePercent !== null
            ? `${info.cpuUsagePercent.toFixed(0)}% in use`
            : "usage not measured"
        }
      />
      <Metric
        label={memUsedKb !== null ? "Memory in use" : "Memory"}
        value={
          memUsedKb !== null
            ? kbToGib(memUsedKb)
            : info.memoryTotalKb !== null
              ? kbToGib(info.memoryTotalKb)
              : NA
        }
        sub={
          info.memoryTotalKb !== null
            ? memUsedKb !== null
              ? `of ${kbToGib(info.memoryTotalKb)}`
              : "available not reported"
            : "unavailable"
        }
      />
      <Metric
        label="Root filesystem"
        value={fs ? pct(fs) : NA}
        sub={
          fs
            ? `${gib(fs.usedBytes)} of ${gib(fs.totalBytes)} used`
            : "unavailable"
        }
      />
    </>
  );
}

function rows(info: ServerInfo): [string, ReactNode][] {
  const u = (p: string[]) => unavailable(info, p);
  const m = (v: string | null, probes: string[]) =>
    v !== null ? <Mono className="break-words">{v}</Mono> : u(probes);
  const mem =
    info.memoryTotalKb !== null
      ? `${kbToGib(info.memoryTotalKb)} total, ${info.memoryAvailableKb !== null ? kbToGib(info.memoryAvailableKb) : "unknown"} available`
      : null;
  const fs = info.rootFs;
  const disk = fs
    ? `${gib(fs.totalBytes)} total, ${gib(fs.usedBytes)} used (${pct(fs)}), ${gib(fs.availableBytes)} available`
    : null;
  return [
    ["Hostname", m(info.hostname, ["hostname"])],
    ["Operating system", osText(info) ?? u(["os"])],
    ["Kernel", m(info.kernel, ["kernel"])],
    ["Architecture", m(info.arch, ["arch"])],
    ["CPU model", info.cpuModel ?? u(["cpuModel"])],
    ["CPU count", info.cpuCount ?? u(["cpuCount"])],
    [
      "CPU usage",
      info.cpuUsagePercent !== null ? (
        `${info.cpuUsagePercent.toFixed(0)}% (about one second sample)`
      ) : (
        <span className="text-fg-muted italic">not measured</span>
      ),
    ],
    [
      "Uptime",
      info.uptimeSeconds !== null
        ? duration(info.uptimeSeconds)
        : u(["uptime"]),
    ],
    ["Memory", mem ?? u(["memory"])],
    ["Swap", swapText(info) ?? u(["swap", "memory"])],
    ["Root filesystem", disk ?? u(["rootFs"])],
  ];
}

function Filesystems({ info }: { info: ServerInfo }) {
  return (
    <div className="flex flex-col gap-2">
      <DataTable
        label="Filesystems"
        rows={info.filesystems}
        rowKey={(f) => `${f.mount}/${f.totalBytes}/${f.usedBytes}`}
        empty="No filesystems reported."
        columns={[
          {
            key: "mount",
            header: "Mount",
            cell: (f) => <Mono>{f.mount}</Mono>,
          },
          {
            key: "total",
            header: "Total",
            align: "right",
            cell: (f) => gib(f.totalBytes),
          },
          {
            key: "used",
            header: "Used",
            align: "right",
            cell: (f) => `${gib(f.usedBytes)} (${pct(f)})`,
          },
          {
            key: "avail",
            header: "Available",
            align: "right",
            cell: (f) => gib(f.availableBytes),
          },
        ]}
      />
      {info.filesystemsTruncated && (
        <p className="text-label text-fg-muted">
          The filesystem list is truncated; some filesystems are not shown.
        </p>
      )}
    </div>
  );
}

/** True when none of the core probes returned anything. */
function nothingReadable(i: ServerInfo): boolean {
  return (
    i.hostname === null &&
    i.os === null &&
    i.kernel === null &&
    i.memoryTotalKb === null &&
    i.rootFs === null
  );
}

/** System section with Refresh/Cancel and AI actions, the state handling and the filesystems. */
export function SystemSection({
  serverId,
  connected,
  entry,
}: {
  serverId: string;
  connected: boolean;
  entry: ServerEntry;
}) {
  const { info, loading, error } = entry;
  const actions = connected && (
    <>
      {loading ? (
        <Button
          variant="secondary"
          size="sm"
          onClick={() => void api.cancelOperation(serverId)}
        >
          Cancel
        </Button>
      ) : (
        <Button
          variant="secondary"
          size="sm"
          onClick={() => void loadServerInfo(serverId)}
        >
          Refresh
        </Button>
      )}
      <AssistButton
        serverId={serverId}
        context={{ kind: "server" }}
        label="This server"
      >
        Analyze with AI
      </AssistButton>
    </>
  );
  const aside = (
    <>
      {info && <span>Observed {localTime(info.info.observedAt)}</span>}
      {actions}
    </>
  );
  let body: ReactNode;
  if (info) {
    body = (
      <>
        {error && <Notice tone="error">{error}</Notice>}
        {info.stale && (
          <Notice tone="warn">
            This information may be out of date: it was observed earlier and the
            server is not connected now.
          </Notice>
        )}
        {nothingReadable(info.info) ? (
          <UnavailableState
            title="Server information is not readable"
            reason={
              info.info.probeErrors.length > 0
                ? info.info.probeErrors
                    .map((e) => `${e.probe}: ${e.message}`)
                    .join("; ")
                : "The server did not return any of the requested values."
            }
          />
        ) : (
          <KeyValue rows={rows(info.info)} />
        )}
      </>
    );
  } else if (loading) {
    body = <LoadingState label="Reading server information…" rows={5} />;
  } else if (error) {
    body = (
      <ErrorState
        title="Could not read server information"
        message={error}
        onRetry={connected ? () => void loadServerInfo(serverId) : undefined}
      />
    );
  } else if (!connected) {
    body = (
      <DisconnectedState message="Connect to read live server information." />
    );
  } else {
    body = (
      <EmptyState
        title="No server information yet"
        description="Server information has not been read in this session."
        action={
          <Button onClick={() => void loadServerInfo(serverId)}>Refresh</Button>
        }
      />
    );
  }
  return (
    <>
      <Section title="System" aside={aside}>
        {body}
      </Section>
      {info &&
        info.info.filesystems.length +
          (info.info.filesystemsTruncated ? 1 : 0) >
          0 && (
          <Section title="Filesystems">
            <Filesystems info={info.info} />
          </Section>
        )}
    </>
  );
}

export function Overview({
  serverId,
  connected,
}: {
  serverId: string;
  connected: boolean;
}) {
  const entry = useServerEntry(serverId);
  return (
    <div className="flex flex-col gap-5">
      {entry.info && (
        <div className="grid grid-cols-[repeat(auto-fit,minmax(140px,1fr))] gap-x-6 gap-y-4">
          <InventoryMetrics info={entry.info.info} />
        </div>
      )}
      <SystemSection serverId={serverId} connected={connected} entry={entry} />
    </div>
  );
}
