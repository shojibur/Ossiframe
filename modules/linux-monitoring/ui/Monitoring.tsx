import { useEffect, useRef, useState } from "react";
import { api, toIpcError } from "@ossiframe/client";
import {
  Button,
  DataTable,
  DisconnectedState,
  LoadingState,
  IconChip,
  Meter,
  MetricChart,
  Notice,
  Panel,
  Section,
  Select,
  StatTile,
  Status,
  Toolbar,
  diskUsedPercent,
  duration,
  errorMessage,
  icons,
  type Column,
} from "@ossiframe/ui";
import { assess, DISK_CRITICAL, DISK_WARN, type Assessment } from "./health";
import {
  PROCESS_EVERY_N_TICKS,
  formatBytes,
  formatPercent,
  formatRate,
  type DeviceRate,
  type Filesystem,
  type ProcRow,
  type RawProcesses,
  type RawSample,
} from "./metrics";
import {
  INTERVALS,
  generation,
  getState,
  recordProcesses,
  recordSample,
  recordSkipped,
  resetProcesses,
  setError,
  setInterval_,
  setPaused,
  useMonitoring,
  type IntervalSec,
} from "./store";

const MODULE = "linux-monitoring";

function useVisible(): boolean {
  const [visible, setVisible] = useState(document.visibilityState === "visible");
  useEffect(() => {
    const on = () => setVisible(document.visibilityState === "visible");
    document.addEventListener("visibilitychange", on);
    return () => document.removeEventListener("visibilitychange", on);
  }, []);
  return visible;
}

/**
 * Polls only while mounted (effect lifetime), visible, not paused and connected.
 * A tick is dropped while the previous one is unresolved. Every reply, also a
 * late one, goes through the store, which drops it if the server was cleared.
 */
function usePolling(serverId: string, active: boolean, intervalSec: IntervalSec, processesOpen: boolean) {
  const inFlight = useRef(false);
  const ticks = useRef(0);
  const procsOpen = useRef(processesOpen);
  useEffect(() => {
    procsOpen.current = processesOpen;
  }, [processesOpen]);
  useEffect(() => {
    if (!active) return;
    let stopped = false;
    const tick = async () => {
      if (inFlight.current || stopped) return;
      inFlight.current = true;
      const n = ticks.current++;
      const gen = generation(serverId);
      try {
        const raw = await api.pollOperation<RawSample>(serverId, MODULE, "sample", null);
        if (raw === null) recordSkipped(serverId, gen);
        else recordSample(serverId, gen, raw);
        const first = getState(serverId).processes === null;
        if (!stopped && procsOpen.current && (first || n % PROCESS_EVERY_N_TICKS === 0)) {
          const p = await api.pollOperation<RawProcesses>(serverId, MODULE, "processes", null);
          if (p !== null) recordProcesses(serverId, gen, p);
        }
      } catch (e) {
        setError(serverId, gen, errorMessage(toIpcError(e)));
      } finally {
        inFlight.current = false;
      }
    };
    void tick();
    const timer = window.setInterval(() => void tick(), intervalSec * 1000);
    return () => {
      stopped = true;
      window.clearInterval(timer);
    };
  }, [serverId, active, intervalSec]);
}

const orDash = (v: number | null | undefined, f: (n: number) => string) => (v === null || v === undefined ? "—" : f(v));

function Devices({ list, a, b }: { list: DeviceRate[]; a: string; b: string }) {
  if (list.length === 0) return <p className="text-label text-fg-muted">No devices reported.</p>;
  return (
    <ul className="text-label text-fg-muted tabular-nums">
      {list.map((d) => (
        <li key={d.name} className="truncate font-mono">
          {d.name}: {a} {orDash(d.a, formatRate)}, {b} {orDash(d.b, formatRate)}
        </li>
      ))}
    </ul>
  );
}

const FS_COLUMNS: Column<Filesystem>[] = [
  {
    key: "mount",
    header: "Mount",
    cell: (f) => (
      <span className="font-mono break-all" title={f.source}>
        {f.mount}
      </span>
    ),
  },
  { key: "used", header: "Used", align: "right", cell: (f) => formatBytes(f.usedBytes) },
  { key: "size", header: "Size", align: "right", cell: (f) => formatBytes(f.totalBytes) },
  { key: "use", header: "Use", align: "right", cell: (f) => orDash(diskUsedPercent(f.usedBytes, f.availableBytes), (p) => `${p}%`) },
  {
    key: "bar",
    header: <span className="sr-only">Usage</span>,
    className: "w-40",
    cell: (f) => <Meter value={diskUsedPercent(f.usedBytes, f.availableBytes)} label={`${f.mount} used`} warnAt={DISK_WARN} criticalAt={DISK_CRITICAL} />,
  },
];

const PROC_COLUMNS: Column<ProcRow>[] = [
  { key: "pid", header: "PID", cell: (p) => <span className="tabular-nums">{p.pid}</span> },
  { key: "user", header: "User", cell: (p) => p.user },
  { key: "comm", header: "Command", cell: (p) => <span className="font-mono break-all">{p.comm}</span> },
  { key: "cpu", header: "CPU (≈)", align: "right", cell: (p) => orDash(p.cpu, formatPercent) },
  { key: "mem", header: "Memory", align: "right", cell: (p) => formatBytes(p.rssKb * 1024) },
];

const HEALTH_VIEW = {
  ok: { icon: icons.CircleCheck, tone: "ok" as const, title: "Everything looks normal" },
  warn: { icon: icons.TriangleAlert, tone: "warn" as const, title: "Worth keeping an eye on" },
  critical: { icon: icons.CircleAlert, tone: "danger" as const, title: "Needs attention now" },
  unknown: { icon: icons.CircleHelp, tone: "info" as const, title: "Not enough data yet" },
};

/** One plain-language answer to "is my server OK?", from the newest sample. */
function HealthSummary({ a }: { a: Assessment }) {
  const v = HEALTH_VIEW[a.level];
  const Icon = v.icon;
  return (
    <section aria-label="Server health" className="flex items-start gap-3 rounded-lg border border-border bg-raised p-4">
      <IconChip icon={<Icon size={18} />} tone={v.tone} className="size-10" />
      <div className="flex min-w-0 flex-1 flex-col gap-2">
        <h2 className="text-section font-semibold text-fg">{v.title}</h2>
        {a.level === "ok" && <p className="text-body text-fg-muted">CPU, memory and disk space are all within normal range. This view updates as new samples arrive.</p>}
        {a.findings.length > 0 && (
          <ul className="flex flex-col gap-1.5">
            {a.findings.map((f) => (
              <li key={f.title} className="flex items-start gap-2 text-body">
                <Status tone={f.level === "critical" ? "error" : "warn"}>
                  <span className="font-medium">{f.title}.</span>
                  <span className="ml-1 text-fg-muted">{f.detail}</span>
                </Status>
              </li>
            ))}
          </ul>
        )}
        {a.unknown.length > 0 && <p className="text-label text-fg-muted">Not checked yet: {a.unknown.join(", ")}.</p>}
      </div>
    </section>
  );
}

export function Monitoring({ serverId, connected }: { serverId: string; connected: boolean }) {
  const s = useMonitoring(serverId);
  const visible = useVisible();
  const [processesOpen, setProcessesOpen] = useState(false);
  usePolling(serverId, connected && visible && !s.paused, s.intervalSec, processesOpen);

  if (!connected && s.entries.length === 0) {
    return <DisconnectedState message="Connect to see live metrics." />;
  }

  const last = s.entries[s.entries.length - 1];
  const col = <T,>(f: (e: (typeof s.entries)[number]) => T) => s.entries.map(f);
  const memPct = (u: number, t: number) => (t > 0 ? (u / t) * 100 : null);
  // Sample times come from the server's uptime difference to the newest sample, anchored at the
  // observed time of that sample. Null across a reboot (uptime went down).
  const lastMs = s.observedAt ? Date.parse(s.observedAt) : NaN;
  const timeLabel = (i: number): string | null => {
    const e = s.entries[i];
    if (!last || !e || Number.isNaN(lastMs) || e.uptime > last.uptime) return null;
    return new Date(lastMs - (last.uptime - e.uptime) * 1000).toLocaleTimeString();
  };
  const liveText = !connected ? "Disconnected" : s.paused ? "Paused" : !visible ? "Stopped while hidden" : "Live";

  return (
    <div className="flex flex-col gap-4">
      <Toolbar aria-label="Monitoring controls">
        <label className="flex items-center gap-2 text-label text-fg-muted">
          Interval
          <span className="w-20">
            <Select value={s.intervalSec} onChange={(e) => setInterval_(serverId, Number(e.target.value) as IntervalSec)}>
              {INTERVALS.map((i) => (
                <option key={i} value={i}>
                  {i} s
                </option>
              ))}
            </Select>
          </span>
        </label>
        <Button variant="secondary" onClick={() => setPaused(serverId, !s.paused)}>
          {s.paused ? "Resume" : "Pause"}
        </Button>
        <span className="text-label text-fg-muted" role="status">
          {liveText}
          {s.observedAt && ` · observed ${new Date(s.observedAt).toLocaleTimeString()}`}
        </span>
        {s.skipped > 0 && (
          <Status tone="warn">
            Skipped {s.skipped}× (other work running)
          </Status>
        )}
      </Toolbar>

      {s.error && <Notice tone="error">{s.error}</Notice>}
      {s.limitations.map((l) => (
        <Notice key={l} tone="warn">
          {l}
        </Notice>
      ))}
      {!last && connected && <LoadingState label="Waiting for the first sample…" rows={3} />}

      {last && (
        <>
          <HealthSummary a={assess(last, s.filesystems)} />

          <Section title="Processor and memory">
            <div className="grid grid-cols-[repeat(auto-fit,minmax(190px,1fr))] gap-3">
              <StatTile
                icon={<icons.Cpu size={16} />}
                label="CPU"
                value={orDash(last.cpu, formatPercent)}
                percent={last.cpu}
                sub={last.cpu === null ? "needs two samples" : "busy right now"}
              />
              <StatTile
                icon={<icons.Gauge size={16} />}
                tone="info"
                label="Load (1 / 5 / 15 min)"
                value={last.load[0].toFixed(2)}
                sub={`${last.load[1].toFixed(2)} / ${last.load[2].toFixed(2)} averages`}
              />
              <StatTile
                icon={<icons.MemoryStick size={16} />}
                tone="ok"
                label="Memory"
                value={orDash(memPct(last.memUsedKb, last.memTotalKb), formatPercent)}
                percent={memPct(last.memUsedKb, last.memTotalKb)}
                sub={`${formatBytes(last.memUsedKb * 1024)} of ${formatBytes(last.memTotalKb * 1024)} used`}
              />
              <StatTile
                icon={<icons.ArrowLeftRight size={16} />}
                tone="info"
                label="Swap"
                value={last.swapTotalKb === 0 ? "none" : orDash(memPct(last.swapUsedKb, last.swapTotalKb), formatPercent)}
                percent={last.swapTotalKb === 0 ? undefined : memPct(last.swapUsedKb, last.swapTotalKb)}
                sub={last.swapTotalKb === 0 ? "not configured" : `${formatBytes(last.swapUsedKb * 1024)} of ${formatBytes(last.swapTotalKb * 1024)} used`}
              />
            </div>
          </Section>

          <Section title="Disk and network">
            <div className="grid grid-cols-[repeat(auto-fit,minmax(190px,1fr))] gap-3">
              <StatTile icon={<icons.ArrowDownToLine size={16} />} tone="info" label="Disk read" value={orDash(last.diskRead, formatRate)} sub="data read from disk" />
              <StatTile icon={<icons.ArrowUpFromLine size={16} />} tone="warn" label="Disk write" value={orDash(last.diskWrite, formatRate)} sub="data written to disk" />
              <StatTile icon={<icons.ArrowDown size={16} />} tone="ok" label="Network receive" value={orDash(last.netRx, formatRate)} sub="data coming in" />
              <StatTile icon={<icons.ArrowUp size={16} />} tone="accent" label="Network transmit" value={orDash(last.netTx, formatRate)} sub="data going out" />
            </div>
            <p className="text-label text-fg-muted">
              Uptime {duration(last.uptime)}. Rates need two samples in a row, so they are blank after a gap, a reboot or a counter reset.
            </p>
          </Section>

          <Section title="History" aside={`${s.entries.length} of 300 samples`}>
            <div className="grid gap-3 md:grid-cols-2">
              <Panel>
                <MetricChart title="CPU usage" area current={orDash(last.cpu, formatPercent)} series={[{ label: "CPU %", points: col((e) => e.cpu) }]} format={(v) => `${v.toFixed(0)}%`} max={100} timeLabel={timeLabel} />
              </Panel>
              <Panel>
                <MetricChart
                  title="Load average"
                  current={`${last.load[0].toFixed(2)} now`}
                  series={[
                    { label: "1 min", points: col((e) => e.load[0]) },
                    { label: "5 min", points: col((e) => e.load[1]) },
                    { label: "15 min", points: col((e) => e.load[2]) },
                  ]}
                  format={(v) => v.toFixed(1)}
                  timeLabel={timeLabel}
                />
              </Panel>
              <Panel>
                <MetricChart
                  title="Memory and swap used"
                  area
                  current={orDash(memPct(last.memUsedKb, last.memTotalKb), formatPercent)}
                  series={[
                    { label: "Memory %", points: col((e) => memPct(e.memUsedKb, e.memTotalKb)) },
                    { label: "Swap %", points: col((e) => memPct(e.swapUsedKb, e.swapTotalKb)) },
                  ]}
                  format={(v) => `${v.toFixed(0)}%`}
                  max={100}
                  timeLabel={timeLabel}
                />
              </Panel>
              <Panel>
                <MetricChart
                  title="Disk throughput"
                  current={`${orDash(last.diskRead, formatRate)} read · ${orDash(last.diskWrite, formatRate)} write`}
                  series={[
                    { label: "Read", points: col((e) => e.diskRead) },
                    { label: "Write", points: col((e) => e.diskWrite) },
                  ]}
                  format={formatRate}
                  timeLabel={timeLabel}
                />
                <Devices list={last.disks} a="read" b="write" />
              </Panel>
              <Panel className="md:col-span-2">
                <MetricChart
                  title="Network throughput"
                  current={`${orDash(last.netRx, formatRate)} in · ${orDash(last.netTx, formatRate)} out`}
                  series={[
                    { label: "Receive", points: col((e) => e.netRx) },
                    { label: "Transmit", points: col((e) => e.netTx) },
                  ]}
                  format={formatRate}
                  timeLabel={timeLabel}
                />
                <Devices list={last.interfaces} a="rx" b="tx" />
              </Panel>
            </div>
          </Section>
        </>
      )}

      {last && (
        <Section title="Filesystems">
          <DataTable label="Filesystems" columns={FS_COLUMNS} rows={s.filesystems} rowKey={(f) => f.source} empty="No filesystems reported." />
        </Section>
      )}

      <Section
        title="Processes (approximate)"
        aside={
          <Button
            variant="secondary"
            size="sm"
            onClick={() => {
              if (processesOpen) resetProcesses(serverId);
              setProcessesOpen(!processesOpen);
            }}
          >
            {processesOpen ? "Hide processes" : "Show processes"}
          </Button>
        }
      >
        {processesOpen && (
          <>
            <p className="text-label text-fg-muted">
              CPU % is approximate: it comes from whole CPU seconds between two reads, taken every {PROCESS_EVERY_N_TICKS} samples. A new process, or a reused process ID, shows — on its first read.
            </p>
            {s.processesNote && <p className="text-label text-fg-muted">{s.processesNote}</p>}
            {s.processes === null ? (
              <LoadingState label="Waiting for the first read…" rows={3} />
            ) : (
              <DataTable label="Processes (approximate)" columns={PROC_COLUMNS} rows={s.processes} rowKey={(p) => String(p.pid)} empty="No processes reported." />
            )}
          </>
        )}
        {!processesOpen && <p className="text-label text-fg-muted">Processes are read only while this list is open.</p>}
      </Section>
    </div>
  );
}
