// Services, Network and Software pages. They read the evidence of the latest assessment for
// this server and endpoint; they never run a command themselves. All remote strings are
// rendered as text.
import { useMemo, useState, type ReactNode } from "react";
import type { ListeningSocket, Package, Service } from "@ossiframe/client";
import {
  DataTable,
  DisconnectedState,
  EmptyState,
  Input,
  LoadingState,
  Mono,
  Notice,
  PageLink,
  Select,
  Toolbar,
  localTime,
  type Column,
} from "@ossiframe/ui";
import type { NetworkEvidence, ServicesEvidence, SoftwareEvidence, StepResult } from "./audit-types";
import { useScanEntry, useServerEndpoint, type ScanEntry } from "./scan-store";

const OVERVIEW_PAGE = "linux-inventory";
const None = <span className="text-fg-faint">none</span>;

interface Source<E> {
  entry: ScanEntry;
  result: StepResult<E> | null;
}

function useStep<E>(serverId: string, connected: boolean, step: string): Source<E> {
  const endpoint = useServerEndpoint(serverId, connected);
  // While the endpoint is unknown, "" never matches a stored endpoint, so nothing shows.
  const entry = useScanEntry(serverId, endpoint ?? "");
  return { entry, result: (entry.results[step] as StepResult<E> | undefined) ?? null };
}

/** Handles the states in which there is no usable list. Returns `null` when the table can show. */
function emptyState(
  { entry, result }: Source<{ available: boolean; limitations: string[] }>,
  connected: boolean,
  step: string,
  noun: string,
): ReactNode | null {
  const overview = (
    <PageLink to={OVERVIEW_PAGE} fallback="the Overview page">
      Overview
    </PageLink>
  );
  if (entry.scanId === 0) {
    return connected ? (
      <EmptyState
        title="No assessment has run for this server yet"
        description={<>Run an assessment from the {overview} page to see {noun}.</>}
      />
    ) : (
      <DisconnectedState
        message={<>No assessment results for this server. Connect and run an assessment from the {overview} page to see {noun}.</>}
      />
    );
  }
  if (!result) {
    if (entry.state === "running") return <LoadingState label={`Waiting for the ${step} step to finish…`} rows={3} />;
    const err = entry.stepErrors[step];
    return (
      <Notice tone={err ? "error" : "warn"}>
        {err ? `The ${step} step failed: ${err}` : `The ${step} step did not run in the latest assessment.`} {entry.stale ? "" : "Run the assessment again to collect it."}
      </Notice>
    );
  }
  if (!result.evidence.available) {
    const why = result.evidence.limitations?.[0] ?? result.checks[0]?.explanation;
    return (
      <Notice tone="warn">
        {noun.charAt(0).toUpperCase() + noun.slice(1)} are unavailable: the data could not be read on the server.
        {why ? ` ${why}` : ""}
      </Notice>
    );
  }
  return null;
}

function Banners({
  entry,
  result,
  truncated,
  limitations,
}: {
  entry: ScanEntry;
  result: StepResult;
  truncated: boolean;
  limitations: string[];
}) {
  return (
    <>
      {entry.stale && (
        <Notice tone="warn">
          This data may be out of date: it was observed {localTime(result.observedAt)} and the server is not connected now.
        </Notice>
      )}
      {truncated && <Notice tone="warn">The list is truncated: some entries are not shown, so absence from this list proves nothing.</Notice>}
      {limitations.length > 0 && (
        <ul className="list-disc pl-5 text-label text-fg-muted">
          {limitations.map((l, i) => (
            <li key={i}>{l}</li>
          ))}
        </ul>
      )}
    </>
  );
}

function Chip({ label, value }: { label: string; value: number }) {
  return (
    <span className="inline-flex items-center gap-1.5 text-label text-fg-muted">
      {label} <span className="font-semibold text-fg tabular-nums">{value}</span>
    </span>
  );
}

function Counts({ children }: { children: ReactNode }) {
  return <div className="flex flex-wrap items-center gap-x-4 gap-y-1">{children}</div>;
}

function Meta({ shown, total, observedAt }: { shown: number; total: number; observedAt: string }) {
  return (
    <>
      <span className="text-label text-fg-muted tabular-nums">
        {shown} of {total}
      </span>
      <span className="text-label text-fg-muted">Observed {localTime(observedAt)}</span>
    </>
  );
}

function SearchBox({ label, placeholder, value, onChange }: { label: string; placeholder: string; value: string; onChange: (v: string) => void }) {
  return (
    <div className="w-64">
      <Input type="search" aria-label={label} placeholder={placeholder} value={value} onChange={(e) => onChange(e.target.value)} />
    </div>
  );
}

// ---- Services ----

type ServiceFilter = "all" | "failed" | "active" | "inactive" | "enabled" | "notLoaded" | "unknown";
const SERVICE_FILTERS: { id: ServiceFilter; label: string }[] = [
  { id: "all", label: "All services" },
  { id: "failed", label: "Failed" },
  { id: "active", label: "Active" },
  { id: "inactive", label: "Inactive" },
  { id: "enabled", label: "Enabled" },
  { id: "notLoaded", label: "Installed, not loaded" },
  { id: "unknown", label: "Has unknown state" },
];

const hasUnknown = (s: Service) => s.load === "unknown" || s.active === "unknown" || s.sub === "unknown" || s.enablement === "unknown";

function serviceMatches(s: Service, f: ServiceFilter): boolean {
  switch (f) {
    case "all":
      return true;
    case "failed":
      return s.active === "failed";
    case "active":
      return s.active === "active";
    case "inactive":
      return s.active === "inactive";
    case "enabled":
      return s.enablement === "enabled";
    case "notLoaded":
      return s.installed && s.load === "unknown";
    case "unknown":
      return hasUnknown(s);
  }
}

export function ServicesPage({ serverId, connected }: { serverId: string; connected: boolean }) {
  const src = useStep<ServicesEvidence>(serverId, connected, "services");
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<ServiceFilter>("all");
  const list = useMemo(() => src.result?.evidence.services ?? [], [src.result]);
  const q = query.trim().toLowerCase();
  const visible = useMemo(
    () =>
      list.filter(
        (s) => serviceMatches(s, filter) && (!q || s.unit.toLowerCase().includes(q) || (s.description ?? "").toLowerCase().includes(q)),
      ),
    [list, filter, q],
  );
  const blocked = emptyState(src, connected, "services", "services");
  if (blocked || !src.result) return blocked;
  const ev = src.result.evidence;
  const count = (f: ServiceFilter) => list.filter((s) => serviceMatches(s, f)).length;
  const columns: Column<Service>[] = [
    { key: "unit", header: "Unit", cell: (s) => <Mono className="break-all">{s.unit}</Mono> },
    { key: "desc", header: "Description", cell: (s) => s.description ?? None },
    { key: "inst", header: "Installed", cell: (s) => (s.installed ? "yes" : "no") },
    { key: "load", header: "Load", cell: (s) => s.load },
    { key: "active", header: "Active", cell: (s) => s.active },
    { key: "sub", header: "Sub", cell: (s) => s.sub },
    { key: "en", header: "Enabled", cell: (s) => s.enablement },
  ];
  return (
    <div className="flex flex-col gap-3">
      <Banners entry={src.entry} result={src.result} truncated={ev.truncated} limitations={ev.limitations ?? []} />
      <Counts>
        <Chip label="Units (loaded or installed)" value={list.length} />
        <Chip label="Installed" value={list.filter((s) => s.installed).length} />
        <Chip label="Loaded" value={list.filter((s) => s.load === "loaded").length} />
        <Chip label="Active" value={count("active")} />
        <Chip label="Failed" value={count("failed")} />
        <Chip label="Enabled" value={count("enabled")} />
        <Chip label="Unknown state" value={count("unknown")} />
      </Counts>
      <Toolbar aria-label="Filters">
        <SearchBox label="Search services" placeholder="Search unit or description" value={query} onChange={setQuery} />
        <div className="w-48">
          <Select aria-label="Filter services" value={filter} onChange={(e) => setFilter(e.target.value as ServiceFilter)}>
            {SERVICE_FILTERS.map((f) => (
              <option key={f.id} value={f.id}>
                {f.label}
              </option>
            ))}
          </Select>
        </div>
        <Meta shown={visible.length} total={list.length} observedAt={src.result.observedAt} />
      </Toolbar>
      <DataTable
        label="Services"
        columns={columns}
        rows={visible}
        rowKey={(s) => s.unit}
        empty={list.length === 0 ? "systemd reported no services." : "No services match the current filters."}
      />
      <p className="text-label text-fg-muted">
        &quot;unknown&quot; means systemd reported no value, for example for an installed unit that is not loaded.
      </p>
    </div>
  );
}

// ---- Network ----

const BINDING_LABEL: Record<ListeningSocket["binding"], string> = {
  loopback: "Loopback",
  wildcard: "Wildcard (all addresses)",
  specific: "Specific address",
};

export function NetworkPage({ serverId, connected }: { serverId: string; connected: boolean }) {
  const src = useStep<NetworkEvidence>(serverId, connected, "network");
  const [query, setQuery] = useState("");
  const [binding, setBinding] = useState<"all" | ListeningSocket["binding"]>("all");
  const [protocol, setProtocol] = useState<"all" | ListeningSocket["protocol"]>("all");
  const list = useMemo(() => src.result?.evidence.sockets ?? [], [src.result]);
  const q = query.trim().toLowerCase();
  const visible = useMemo(
    () =>
      list.filter(
        (s) =>
          (binding === "all" || s.binding === binding) &&
          (protocol === "all" || s.protocol === protocol) &&
          (!q || `${s.address} ${s.port} ${s.process?.name ?? ""} ${s.process?.pid ?? ""}`.toLowerCase().includes(q)),
      ),
    [list, binding, protocol, q],
  );
  const blocked = emptyState(src, connected, "network", "listening sockets");
  if (blocked || !src.result) return blocked;
  const ev = src.result.evidence;
  const hidden = list.filter((s) => s.process === null).length;
  const columns: Column<ListeningSocket>[] = [
    { key: "proto", header: "Protocol", cell: (s) => s.protocol.toUpperCase() },
    { key: "addr", header: "Address", cell: (s) => <Mono className="break-all">{s.address}</Mono> },
    { key: "port", header: "Port", align: "right", cell: (s) => s.port },
    { key: "family", header: "Family", cell: (s) => s.family },
    { key: "binding", header: "Binding", cell: (s) => BINDING_LABEL[s.binding] },
    { key: "private", header: "Private", cell: (s) => (s.private ? "yes" : "no") },
    {
      key: "proc",
      header: "Process",
      cell: (s) => (s.process ? `${s.process.name} (${s.process.pid})` : <span className="text-fg-muted italic">not visible</span>),
    },
  ];
  return (
    <div className="flex flex-col gap-3">
      <Banners entry={src.entry} result={src.result} truncated={ev.truncated} limitations={ev.limitations ?? []} />
      <Counts>
        <Chip label="Listening" value={list.length} />
        <Chip label="Loopback" value={list.filter((s) => s.binding === "loopback").length} />
        <Chip label="Wildcard" value={list.filter((s) => s.binding === "wildcard").length} />
        <Chip label="Process not visible" value={hidden} />
      </Counts>
      <Toolbar aria-label="Filters">
        <SearchBox label="Search sockets" placeholder="Search address, port, process" value={query} onChange={setQuery} />
        <div className="w-52">
          <Select aria-label="Filter by binding" value={binding} onChange={(e) => setBinding(e.target.value as typeof binding)}>
            <option value="all">All bindings</option>
            {(Object.keys(BINDING_LABEL) as (keyof typeof BINDING_LABEL)[]).map((b) => (
              <option key={b} value={b}>
                {BINDING_LABEL[b]}
              </option>
            ))}
          </Select>
        </div>
        <div className="w-32">
          <Select aria-label="Filter by protocol" value={protocol} onChange={(e) => setProtocol(e.target.value as typeof protocol)}>
            <option value="all">TCP and UDP</option>
            <option value="tcp">TCP</option>
            <option value="udp">UDP</option>
          </Select>
        </div>
        <Meta shown={visible.length} total={list.length} observedAt={src.result.observedAt} />
      </Toolbar>
      <DataTable
        label="Listening sockets"
        columns={columns}
        rows={visible}
        rowKey={(s) => `${s.protocol}/${s.address}/${s.port}/${s.process?.pid ?? ""}`}
        empty={list.length === 0 ? "No listening sockets were reported." : "No sockets match the current filters."}
      />
      <p className="text-label text-fg-muted">
        &quot;Private&quot; means a loopback, private-range or link-local address. A process is not visible when the
        connected user may not read it. A non-loopback address is not proof that the port is reachable from the internet.
      </p>
    </div>
  );
}

// ---- Software ----

export function SoftwarePage({ serverId, connected }: { serverId: string; connected: boolean }) {
  const src = useStep<SoftwareEvidence>(serverId, connected, "software");
  const [query, setQuery] = useState("");
  const list: Package[] = useMemo(() => src.result?.evidence.packages ?? [], [src.result]);
  const q = query.trim().toLowerCase();
  const visible = useMemo(() => list.filter((p) => !q || p.name.toLowerCase().includes(q) || p.version.toLowerCase().includes(q)), [list, q]);
  const blocked = emptyState(src, connected, "software", "installed software");
  if (blocked || !src.result) return blocked;
  const ev = src.result.evidence;
  const columns: Column<Package>[] = [
    { key: "name", header: "Package", cell: (p) => <Mono className="break-all">{p.name}</Mono> },
    { key: "version", header: "Version", cell: (p) => <Mono className="break-all">{p.version}</Mono> },
  ];
  return (
    <div className="flex flex-col gap-3">
      <Notice tone="info">
        Detection uses the dpkg package database only. Software installed another way (source builds, containers, snap,
        language package managers) is not detected, and a package missing from this list may still be present.
      </Notice>
      <Banners entry={src.entry} result={src.result} truncated={ev.truncated} limitations={ev.limitations ?? []} />
      <Toolbar aria-label="Filters">
        <SearchBox label="Search software" placeholder="Search package or version" value={query} onChange={setQuery} />
        <Meta shown={visible.length} total={list.length} observedAt={src.result.observedAt} />
      </Toolbar>
      <DataTable
        label="Installed software"
        columns={columns}
        rows={visible}
        rowKey={(p) => `${p.name}/${p.version}`}
        empty={list.length === 0 ? "None of the checked server packages are installed through dpkg." : "No packages match the search."}
      />
    </div>
  );
}
