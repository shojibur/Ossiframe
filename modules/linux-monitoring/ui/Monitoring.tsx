import { useEffect, useRef, useState } from "react";
import { api, toIpcError } from "@ossiframe/client";
import { Button, MetricChart, Notice, diskUsedPercent, duration, errorMessage } from "@ossiframe/ui";
import { PROCESS_EVERY_N_TICKS, formatBytes, formatPercent, formatRate, type DeviceRate, type RawProcesses, type RawSample } from "./metrics";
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

function Card({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="flex flex-col gap-2 rounded-lg border border-slate-200 p-4 dark:border-slate-800">
      <h3 className="text-xs font-semibold text-slate-500 uppercase dark:text-slate-400">{title}</h3>
      {children}
    </section>
  );
}
const Big = ({ children }: { children: React.ReactNode }) => (
  <p className="text-lg font-semibold tabular-nums">{children}</p>
);
const Small = ({ children }: { children: React.ReactNode }) => (
  <p className="text-xs text-slate-500 tabular-nums dark:text-slate-400">{children}</p>
);
const orDash = (v: number | null | undefined, f: (n: number) => string) => (v === null || v === undefined ? "—" : f(v));

function Devices({ list, a, b }: { list: DeviceRate[]; a: string; b: string }) {
  if (list.length === 0) return <Small>No devices reported.</Small>;
  return (
    <ul className="text-xs text-slate-500 tabular-nums dark:text-slate-400">
      {list.map((d) => (
        <li key={d.name} className="font-mono">
          {d.name}: {a} {orDash(d.a, formatRate)}, {b} {orDash(d.b, formatRate)}
        </li>
      ))}
    </ul>
  );
}

export function Monitoring({ serverId, connected }: { serverId: string; connected: boolean }) {
  const s = useMonitoring(serverId);
  const visible = useVisible();
  const [processesOpen, setProcessesOpen] = useState(false);
  usePolling(serverId, connected && visible && !s.paused, s.intervalSec, processesOpen);

  if (!connected && s.entries.length === 0) {
    return <p className="text-sm text-slate-500">Connect to see live metrics.</p>;
  }
  const last = s.entries[s.entries.length - 1];
  const col = <T,>(f: (e: (typeof s.entries)[number]) => T) => s.entries.map(f);
  const memPct = (u: number, t: number) => (t > 0 ? (u / t) * 100 : null);

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-3">
        <label className="flex items-center gap-2 text-sm">
          Interval
          <select
            className="rounded-md border border-slate-300 bg-transparent px-2 py-1 text-sm dark:border-slate-700"
            value={s.intervalSec}
            onChange={(e) => setInterval_(serverId, Number(e.target.value) as IntervalSec)}
          >
            {INTERVALS.map((i) => (
              <option key={i} value={i}>
                {i} s
              </option>
            ))}
          </select>
        </label>
        <Button variant="secondary" onClick={() => setPaused(serverId, !s.paused)}>
          {s.paused ? "Resume" : "Pause"}
        </Button>
        <span className="text-xs text-slate-500" role="status">
          {!connected ? "Disconnected" : s.paused ? "Paused" : !visible ? "Stopped while hidden" : "Live"}
          {s.observedAt && ` · last sample ${new Date(s.observedAt).toLocaleTimeString()}`}
          {s.entries.length > 0 && ` · ${s.entries.length} of 300 samples`}
        </span>
        {s.skipped > 0 && (
          <span className="text-xs text-amber-700 dark:text-amber-400" role="status">
            Skipped {s.skipped}× (other work is running on this server)
          </span>
        )}
      </div>
      {s.error && <Notice tone="error">{s.error}</Notice>}
      {s.limitations.map((l) => (
        <Notice key={l} tone="warn">
          {l}
        </Notice>
      ))}
      {!last && connected && <p className="text-sm text-slate-500">Waiting for the first sample…</p>}
      {last && (
        <div className="grid gap-4 lg:grid-cols-2">
          <Card title="CPU">
            <Big>{orDash(last.cpu, formatPercent)}</Big>
            <MetricChart title="CPU usage" series={[{ label: "CPU %", points: col((e) => e.cpu) }]} format={(v) => `${v.toFixed(0)}%`} max={100} />
            {last.cpu === null && <Small>Needs two samples; shown as — after a gap, reboot or counter reset.</Small>}
          </Card>
          <Card title="Load average">
            <Big>
              {last.load[0].toFixed(2)} / {last.load[1].toFixed(2)} / {last.load[2].toFixed(2)}
            </Big>
            <Small>1 / 5 / 15 minutes</Small>
            <MetricChart
              title="Load average"
              series={[
                { label: "1 min", points: col((e) => e.load[0]) },
                { label: "5 min", points: col((e) => e.load[1]) },
                { label: "15 min", points: col((e) => e.load[2]) },
              ]}
              format={(v) => v.toFixed(1)}
            />
          </Card>
          <Card title="Memory and swap">
            <Big>
              {formatBytes(last.memUsedKb * 1024)} / {formatBytes(last.memTotalKb * 1024)} ({orDash(memPct(last.memUsedKb, last.memTotalKb), formatPercent)})
            </Big>
            <Small>
              Swap:{" "}
              {last.swapTotalKb === 0
                ? "none configured"
                : `${formatBytes(last.swapUsedKb * 1024)} / ${formatBytes(last.swapTotalKb * 1024)} (${orDash(memPct(last.swapUsedKb, last.swapTotalKb), formatPercent)})`}
            </Small>
            <MetricChart
              title="Memory and swap used"
              series={[
                { label: "Memory %", points: col((e) => memPct(e.memUsedKb, e.memTotalKb)) },
                { label: "Swap %", points: col((e) => memPct(e.swapUsedKb, e.swapTotalKb)) },
              ]}
              format={(v) => `${v.toFixed(0)}%`}
              max={100}
            />
          </Card>
          <Card title="Disk I/O">
            <Big>
              Read {orDash(last.diskRead, formatRate)} · Write {orDash(last.diskWrite, formatRate)}
            </Big>
            <MetricChart
              title="Disk throughput"
              series={[
                { label: "Read", points: col((e) => e.diskRead) },
                { label: "Write", points: col((e) => e.diskWrite) },
              ]}
              format={formatRate}
            />
            <Devices list={last.disks} a="read" b="write" />
          </Card>
          <Card title="Network">
            <Big>
              Receive {orDash(last.netRx, formatRate)} · Transmit {orDash(last.netTx, formatRate)}
            </Big>
            <MetricChart
              title="Network throughput"
              series={[
                { label: "Receive", points: col((e) => e.netRx) },
                { label: "Transmit", points: col((e) => e.netTx) },
              ]}
              format={formatRate}
            />
            <Devices list={last.interfaces} a="rx" b="tx" />
          </Card>
          <Card title="Filesystems">
            {s.filesystems.length === 0 ? (
              <Small>No filesystems reported.</Small>
            ) : (
              <div className="overflow-x-auto rounded-md border border-slate-200 dark:border-slate-800">
                <table className="w-full text-left text-sm">
                  <thead className="bg-slate-50 text-xs text-slate-500 uppercase dark:bg-slate-900 dark:text-slate-400">
                    <tr>
                      <th className="px-3 py-1.5 font-medium">Mount</th>
                      <th className="px-3 py-1.5 text-right font-medium">Used</th>
                      <th className="px-3 py-1.5 text-right font-medium">Size</th>
                      <th className="px-3 py-1.5 text-right font-medium">Use</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                    {s.filesystems.map((f) => (
                      <tr key={f.source}>
                        <td className="px-3 py-1.5 font-mono text-[13px] break-all" title={f.source}>
                          {f.mount}
                        </td>
                        <td className="px-3 py-1.5 text-right tabular-nums">{formatBytes(f.usedBytes)}</td>
                        <td className="px-3 py-1.5 text-right tabular-nums">{formatBytes(f.totalBytes)}</td>
                        <td className="px-3 py-1.5 text-right tabular-nums">{orDash(diskUsedPercent(f.usedBytes, f.availableBytes), (p) => `${p}%`)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </Card>
        </div>
      )}
      {last && <Small>Uptime {duration(last.uptime)}</Small>}
      <Card title="Processes (approximate)">
        <div>
          <Button
            variant="secondary"
            onClick={() => {
              if (processesOpen) resetProcesses(serverId);
              setProcessesOpen(!processesOpen);
            }}
          >
            {processesOpen ? "Hide processes" : "Show processes"}
          </Button>
        </div>
        {processesOpen && (
          <>
            <Small>
              CPU % is approximate: it comes from whole CPU seconds between two reads, taken every {PROCESS_EVERY_N_TICKS} samples. A new process, or a reused process ID, shows — on its first read.
            </Small>
            {s.processesNote && <Small>{s.processesNote}</Small>}
            {s.processes === null ? (
              <Small>Waiting for the first read…</Small>
            ) : (
              <div className="overflow-x-auto rounded-md border border-slate-200 dark:border-slate-800">
                <table className="w-full text-left text-sm">
                  <thead className="bg-slate-50 text-xs text-slate-500 uppercase dark:bg-slate-900 dark:text-slate-400">
                    <tr>
                      <th className="px-3 py-1.5 font-medium">PID</th>
                      <th className="px-3 py-1.5 font-medium">User</th>
                      <th className="px-3 py-1.5 font-medium">Command</th>
                      <th className="px-3 py-1.5 text-right font-medium">CPU (≈)</th>
                      <th className="px-3 py-1.5 text-right font-medium">Memory</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                    {s.processes.map((p) => (
                      <tr key={p.pid}>
                        <td className="px-3 py-1.5 tabular-nums">{p.pid}</td>
                        <td className="px-3 py-1.5">{p.user}</td>
                        <td className="px-3 py-1.5 font-mono text-[13px] break-all">{p.comm}</td>
                        <td className="px-3 py-1.5 text-right tabular-nums">{orDash(p.cpu, formatPercent)}</td>
                        <td className="px-3 py-1.5 text-right tabular-nums">{formatBytes(p.rssKb * 1024)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </>
        )}
      </Card>
    </div>
  );
}
