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
  Meter,
  Mono,
  Notice,
  Section,
  StatTile,
  UnavailableState,
  icons,
  diskUsedPercent,
  duration,
  gib,
  kbToGib,
  localTime,
  IconChip,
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

/** Key metrics from the inventory: uptime, CPU, memory, root filesystem. Renders tiles for a grid parent. */
export function InventoryMetrics({ info }: { info: ServerInfo }) {
  const memUsedKb =
    info.memoryTotalKb !== null && info.memoryAvailableKb !== null
      ? info.memoryTotalKb - info.memoryAvailableKb
      : null;
  const memPercent =
    memUsedKb !== null && info.memoryTotalKb
      ? (memUsedKb / info.memoryTotalKb) * 100
      : null;
  const fs = info.rootFs;
  const fsPercent = fs ? diskUsedPercent(fs.usedBytes, fs.availableBytes) : null;
  return (
    <>
      <StatTile
        icon={<icons.Clock size={16} />}
        tone="info"
        label="Uptime"
        value={info.uptimeSeconds !== null ? duration(info.uptimeSeconds) : NA}
        sub={info.uptimeSeconds === null ? "unavailable" : "since the last boot"}
      />
      <StatTile
        icon={<icons.Cpu size={16} />}
        label={info.cpuCount !== null ? `CPU · ${info.cpuCount} ${info.cpuCount === 1 ? "core" : "cores"}` : "CPU"}
        value={info.cpuUsagePercent !== null ? `${info.cpuUsagePercent.toFixed(0)}%` : NA}
        percent={info.cpuUsagePercent}
        sub={info.cpuUsagePercent !== null ? "in use (one second sample)" : "usage not measured"}
      />
      <StatTile
        icon={<icons.MemoryStick size={16} />}
        tone="ok"
        label={memUsedKb !== null ? "Memory in use" : "Memory"}
        value={
          memUsedKb !== null
            ? kbToGib(memUsedKb)
            : info.memoryTotalKb !== null
              ? kbToGib(info.memoryTotalKb)
              : NA
        }
        percent={memUsedKb !== null ? memPercent : undefined}
        sub={
          info.memoryTotalKb !== null
            ? memUsedKb !== null
              ? `of ${kbToGib(info.memoryTotalKb)}${memPercent !== null ? ` · ${memPercent.toFixed(0)}%` : ""}`
              : "available not reported"
            : "unavailable"
        }
      />
      <StatTile
        icon={<icons.HardDrive size={16} />}
        tone="info"
        label="Root filesystem"
        value={fs ? pct(fs) : NA}
        percent={fs ? fsPercent : undefined}
        sub={
          fs
            ? `${gib(fs.usedBytes)} of ${gib(fs.totalBytes)} used`
            : "unavailable"
        }
      />
    </>
  );
}

/** Who this server is: host name, operating system, kernel and architecture, at a glance. */
function Identity({ info }: { info: ServerInfo }) {
  const parts = [osText(info), info.kernel ? `Linux ${info.kernel}` : null, info.arch].filter(Boolean);
  if (!info.hostname && parts.length === 0) return null;
  return (
    <div className="flex items-center gap-3">
      <IconChip icon={<icons.Server size={18} />} className="size-10" />
      <div className="flex min-w-0 flex-col">
        <span className="truncate text-title font-semibold text-fg">{info.hostname ?? "Server"}</span>
        {parts.length > 0 && <span className="truncate text-body text-fg-muted">{parts.join(" · ")}</span>}
      </div>
    </div>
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
          {
            key: "usage",
            header: "Usage",
            className: "w-40",
            cell: (f) => (
              <Meter
                value={diskUsedPercent(f.usedBytes, f.availableBytes)}
                label={`${f.mount} used`}
              />
            ),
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
      {entry.info && <Identity info={entry.info.info} />}
      {entry.info && (
        <div className="grid grid-cols-[repeat(auto-fit,minmax(190px,1fr))] gap-3">
          <InventoryMetrics info={entry.info.info} />
        </div>
      )}
      <SystemSection serverId={serverId} connected={connected} entry={entry} />
    </div>
  );
}
