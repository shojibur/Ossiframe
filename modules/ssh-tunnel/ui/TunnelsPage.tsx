import { useCallback, useEffect, useRef, useState } from "react";
import {
  TUNNEL_LIMITS,
  TUNNEL_LOOPBACK,
  TUNNEL_PRESETS,
  tunnelApi,
  type IpcError,
  type TunnelConfig,
  type TunnelInput,
  type TunnelPreset,
  type TunnelView,
} from "@ossiframe/client";
import {
  Button,
  ConfirmDialog,
  DataTable,
  Dialog,
  DisconnectedState,
  EmptyState,
  Field,
  IconButton,
  Input,
  LoadingState,
  Menu,
  MenuContent,
  MenuItem,
  MenuTrigger,
  Mono,
  Notice,
  Select,
  Status,
  Toolbar,
  errorMessage,
  icons,
  localTime,
  type Column,
} from "@ossiframe/ui";
const SAFETY =
  "While a tunnel runs, any program on this computer can connect to its local port and reach the destination through the server. Forwarding is not read-only: database or admin clients used through a tunnel can change the remote service.";
function asIpc(e: unknown): IpcError | null {
  return e && typeof e === "object" && "kind" in e ? (e as IpcError) : null;
}
function describe(e: unknown): string {
  const err = asIpc(e);
  return err ? errorMessage(err) : "Something went wrong.";
}
function humanBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const units = ["KiB", "MiB", "GiB", "TiB"];
  let v = n;
  let i = -1;
  do {
    v /= 1024;
    i += 1;
  } while (v >= 1024 && i < units.length - 1);
  return `${v.toFixed(v < 10 ? 1 : 0)} ${units[i]}`;
}
/** IPv6 literals are shown in brackets. */
function destination(host: string, port: number): string {
  return `${host.includes(":") && !host.startsWith("[") ? `[${host}]` : host}:${port}`;
}
function useVisible(): boolean {
  const [visible, setVisible] = useState(document.visibilityState === "visible");
  useEffect(() => {
    const on = () => setVisible(document.visibilityState === "visible");
    document.addEventListener("visibilitychange", on);
    return () => document.removeEventListener("visibilitychange", on);
  }, []);
  return visible;
}
export function TunnelsPage({ serverId, connected }: { serverId: string; connected: boolean }) {
  return <Tunnels key={serverId} serverId={serverId} connected={connected} />;
}
function Tunnels({ serverId, connected }: { serverId: string; connected: boolean }) {
  const visible = useVisible();
  const [views, setViews] = useState<TunnelView[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<ReadonlySet<string>>(new Set());
  const [copied, setCopied] = useState<string | null>(null);
  const [editing, setEditing] = useState<{ config: TunnelConfig | null } | null>(null);
  const [deleting, setDeleting] = useState<TunnelConfig | null>(null);
  const copyTimer = useRef<number | undefined>(undefined);
  const seq = useRef(0);
  const refresh = useCallback(async () => {
    const n = ++seq.current;
    try {
      const v = await tunnelApi.list(serverId);
      if (n !== seq.current) return;
      setViews(v);
      setError(null);
    } catch (e) {
      if (n !== seq.current) return;
      setError(describe(e));
      setViews((x) => x ?? []);
    }
  }, [serverId]);
  // Reload when the connection changes. The state is set in the promise callbacks, not in the effect body.
  useEffect(() => {
    const n = ++seq.current;
    tunnelApi.list(serverId).then(
      (v) => {
        if (n !== seq.current) return;
        setViews(v);
        setError(null);
      },
      (e) => {
        if (n !== seq.current) return;
        setError(describe(e));
        setViews((x) => x ?? []);
      },
    );
  }, [serverId, connected]);
  useEffect(() => {
    if (!connected || !visible) return;
    const t = window.setInterval(() => void refresh(), 1000);
    return () => window.clearInterval(t);
  }, [connected, visible, refresh]);
  useEffect(() => () => window.clearTimeout(copyTimer.current), []);
  const withBusy = async (id: string, fn: () => Promise<unknown>) => {
    setBusy((b) => new Set(b).add(id));
    setError(null);
    try {
      await fn();
    } catch (e) {
      setError(describe(e));
    } finally {
      setBusy((b) => {
        const next = new Set(b);
        next.delete(id);
        return next;
      });
      await refresh();
    }
  };
  const copy = (v: TunnelView) => {
    navigator.clipboard.writeText(`${TUNNEL_LOOPBACK}:${v.config.localPort}`).then(
      () => {
        setCopied(v.config.id);
        window.clearTimeout(copyTimer.current);
        copyTimer.current = window.setTimeout(() => setCopied(null), 1500);
      },
      () => setError("Could not copy to the clipboard."),
    );
  };
  const columns: Column<TunnelView>[] = [
    { key: "name", header: "Name", cell: (v) => <span className="break-words">{v.config.name}</span> },
    {
      key: "local",
      header: "Local endpoint",
      cell: (v) => (
        <span className="flex items-center gap-1">
          <Mono className="whitespace-nowrap break-normal">{`${TUNNEL_LOOPBACK}:${v.config.localPort}`}</Mono>
          <IconButton size="sm" label="Copy endpoint" icon={<icons.Copy size={14} />} onClick={() => copy(v)} />
          {copied === v.config.id && <Status tone="ok">Copied</Status>}
        </span>
      ),
    },
    {
      key: "dest",
      header: "Destination",
      cell: (v) => (
        <span className="flex flex-wrap items-baseline gap-x-1">
          <Mono className="whitespace-nowrap break-normal">{destination(v.config.remoteHost, v.config.remotePort)}</Mono>
          <span className="text-label text-fg-muted">via server</span>
        </span>
      ),
    },
    {
      key: "listener",
      header: "Listener",
      cell: (v) => {
        const s = v.status;
        if (s?.listener === "listening") return <Status tone="ok">Listening</Status>;
        return <Status tone="neutral">{s?.stopReason === "disconnected" ? "Stopped: server disconnected" : "Stopped"}</Status>;
      },
    },
    {
      key: "destState",
      header: "Destination state",
      cell: (v) => {
        const s = v.status;
        if (!s || s.destination === "untested") return <Status tone="neutral">Not tested yet</Status>;
        // A stopped tunnel's result is history, not current reachability.
        if (s.listener === "stopped") {
          return (
            <span className="flex flex-col">
              <Status tone="neutral">{s.destination === "reachable" ? "Last run: reached" : "Last run: refused"}</Status>
              {s.destination === "refused" && s.destinationMessage && (
                <span className="text-label break-words text-fg-muted">{s.destinationMessage}</span>
              )}
              {s.destinationCheckedAt && (
                <span className="text-label text-fg-muted">Checked {localTime(s.destinationCheckedAt)}, not now</span>
              )}
            </span>
          );
        }
        if (s.destination === "reachable") {
          return (
            <span className="flex flex-col">
              <Status tone="ok">Reachable</Status>
              {s.destinationCheckedAt && <span className="text-label text-fg-muted">{localTime(s.destinationCheckedAt)}</span>}
            </span>
          );
        }
        return (
          <span className="flex flex-col">
            <Status tone="error">Refused</Status>
            {s.destinationMessage && <span className="text-label break-words">{s.destinationMessage}</span>}
            {s.destinationCheckedAt && <span className="text-label text-fg-muted">{localTime(s.destinationCheckedAt)}</span>}
          </span>
        );
      },
    },
    {
      key: "conns",
      header: "Connections",
      cell: (v) => {
        const s = v.status;
        if (!s) return "0 / 0";
        return (
          <span>
            {s.openConnections} / {s.totalConnections}
            {s.pendingOpens > 0 && <span className="text-fg-muted"> · pending {s.pendingOpens}</span>}
            {s.rejectedConnections > 0 && <span className="text-fg-muted"> · rejected {s.rejectedConnections}</span>}
          </span>
        );
      },
    },
    {
      key: "traffic",
      header: "Traffic",
      cell: (v) => (
        <span className="flex flex-col whitespace-nowrap tabular-nums">
          <span>↑ {humanBytes(v.status?.bytesSent ?? 0)}</span>
          <span>↓ {humanBytes(v.status?.bytesReceived ?? 0)}</span>
        </span>
      ),
    },
    {
      key: "actions",
      header: <span className="sr-only">Actions</span>,
      // Stays visible at the right edge when a narrow window scrolls the table.
      className: "sticky right-0 border-l border-border bg-surface [thead_&]:bg-sidebar",
      cell: (v) => {
        const id = v.config.id;
        const working = busy.has(id);
        const running = v.status?.listener === "listening";
        return (
          <span className="flex items-center justify-end gap-1 whitespace-nowrap">
            {running ? (
              <Button size="sm" variant="secondary" disabled={!connected || working} onClick={() => void withBusy(id, () => tunnelApi.stop(serverId, id))}>
                Stop
              </Button>
            ) : (
              <Button size="sm" variant="secondary" disabled={!connected || working} onClick={() => void withBusy(id, () => tunnelApi.start(serverId, id))}>
                Start
              </Button>
            )}
            <Menu>
              <MenuTrigger asChild>
                <IconButton size="sm" label={`More actions for ${v.config.name}`} icon={<icons.MoreHorizontal size={14} />} disabled={working} />
              </MenuTrigger>
              <MenuContent align="end" className="min-w-32">
                {/* A running tunnel is stopped before it can be edited. */}
                <MenuItem disabled={running} onSelect={() => setEditing({ config: v.config })}>
                  Edit
                </MenuItem>
                <MenuItem className="text-danger" onSelect={() => setDeleting(v.config)}>
                  Delete
                </MenuItem>
              </MenuContent>
            </Menu>
          </span>
        );
      },
    },
  ];
  const newButton = (
    <Button onClick={() => setEditing({ config: null })}>
      <icons.Plus size={14} aria-hidden /> New tunnel
    </Button>
  );
  return (
    <div className="flex flex-col gap-4">
      <Notice tone="warn">{SAFETY}</Notice>
      {!connected && <DisconnectedState message="Connect to this server to start or stop tunnels. Saved tunnels are listed below." />}
      {error && <Notice tone="error">{error}</Notice>}
      {views === null ? (
        <LoadingState label="Loading tunnels…" />
      ) : views.length === 0 ? (
        <EmptyState title="No tunnels yet" description="A tunnel forwards a port on this computer to a destination reached through the server." action={newButton} />
      ) : (
        <>
          <Toolbar aria-label="Tunnels">{newButton}</Toolbar>
          <DataTable label="Tunnels" columns={columns} rows={views} rowKey={(v) => v.config.id} empty="No tunnels." />
        </>
      )}
      {editing && (
        <TunnelDialog
          key={editing.config?.id ?? "new"}
          serverId={serverId}
          config={editing.config}
          onClose={() => setEditing(null)}
          onSaved={() => {
            setEditing(null);
            void refresh();
          }}
        />
      )}
      <ConfirmDialog
        open={deleting !== null}
        onOpenChange={(o) => !o && setDeleting(null)}
        title={`Delete ${deleting?.name ?? "tunnel"}`}
        description="This removes the saved tunnel. If it is running, it is stopped first and its connections are closed."
        confirmLabel="Delete"
        destructive
        busy={deleting !== null && busy.has(deleting.id)}
        onConfirm={() => {
          const t = deleting;
          setDeleting(null);
          if (t) void withBusy(t.id, () => tunnelApi.remove(serverId, t.id));
        }}
      />
    </div>
  );
}
type FieldName = "name" | "localPort" | "remoteHost" | "remotePort";
type Errors = Partial<Record<FieldName, string>>;
function parsePort(s: string, min: number): number | null {
  if (!/^\d+$/.test(s.trim())) return null;
  const n = Number(s);
  return n >= min && n <= 65535 ? n : null;
}
function validate(f: { name: string; localPort: string; remoteHost: string; remotePort: string }): Errors {
  const e: Errors = {};
  const name = f.name.trim();
  if (!name) e.name = "Enter a name.";
  else if ([...name].length > TUNNEL_LIMITS.maxNameChars) e.name = `Use at most ${TUNNEL_LIMITS.maxNameChars} characters.`;
  if (parsePort(f.localPort, TUNNEL_LIMITS.minLocalPort) === null) e.localPort = `Enter a port from ${TUNNEL_LIMITS.minLocalPort} to 65535.`;
  const host = f.remoteHost.trim();
  if (!host) e.remoteHost = "Enter a host.";
  else if (host.length > 253) e.remoteHost = "Use at most 253 characters.";
  if (parsePort(f.remotePort, 1) === null) e.remotePort = "Enter a port from 1 to 65535.";
  return e;
}
function TunnelDialog({
  serverId,
  config,
  onClose,
  onSaved,
}: {
  serverId: string;
  config: TunnelConfig | null;
  onClose: () => void;
  onSaved: () => void;
}) {
  const [preset, setPreset] = useState<TunnelPreset>(config?.preset ?? "custom");
  const [name, setName] = useState(config?.name ?? "");
  const [localPort, setLocalPort] = useState(config ? String(config.localPort) : "");
  const [remoteHost, setRemoteHost] = useState(config?.remoteHost ?? TUNNEL_LOOPBACK);
  const [remotePort, setRemotePort] = useState(config ? String(config.remotePort) : "");
  const [errors, setErrors] = useState<Errors>({});
  const [notice, setNotice] = useState<string | null>(null);
  const [pending, setPending] = useState(false);
  const clear = (f: FieldName) => setErrors((x) => ({ ...x, [f]: undefined }));
  const choosePreset = (next: TunnelPreset) => {
    const prevSuggestion = TUNNEL_PRESETS[preset].localPort;
    const p = TUNNEL_PRESETS[next];
    setPreset(next);
    if (p.remotePort !== null) {
      setRemotePort(String(p.remotePort));
      clear("remotePort");
    }
    if (p.localPort !== null && (localPort === "" || localPort === String(prevSuggestion))) {
      setLocalPort(String(p.localPort));
      clear("localPort");
    }
  };
  const suggest = async () => {
    setNotice(null);
    try {
      setLocalPort(String(await tunnelApi.suggestPort()));
      clear("localPort");
    } catch (e) {
      setNotice(describe(e));
    }
  };
  const save = async () => {
    const found = validate({ name, localPort, remoteHost, remotePort });
    setErrors(found);
    setNotice(null);
    if (Object.keys(found).length > 0) return;
    const input: TunnelInput = {
      name: name.trim(),
      localPort: Number(localPort),
      remoteHost: remoteHost.trim(),
      remotePort: Number(remotePort),
      preset,
    };
    setPending(true);
    try {
      await tunnelApi.save(serverId, input, config?.id);
      onSaved();
    } catch (e) {
      const err = asIpc(e);
      if (err?.kind === "validation" && (err.field === "name" || err.field === "localPort" || err.field === "remoteHost" || err.field === "remotePort")) {
        setErrors({ [err.field]: err.message });
      } else if (err?.kind === "tunnel" && err.reason === "portInUse") {
        setErrors({ localPort: errorMessage(err) });
      } else {
        setNotice(describe(e));
      }
    } finally {
      setPending(false);
    }
  };
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && !pending && onClose()}
      title={config ? "Edit tunnel" : "New tunnel"}
      footer={
        <>
          <Button variant="secondary" onClick={onClose} disabled={pending}>
            Cancel
          </Button>
          <Button disabled={pending} onClick={() => void save()}>
            Save
          </Button>
        </>
      }
    >
      <form
        className="flex flex-col gap-3"
        noValidate
        onSubmit={(e) => {
          e.preventDefault();
          if (!pending) void save();
        }}
      >
        {notice && <Notice tone="error">{notice}</Notice>}
        <Field label="Preset">
          {(p) => (
            <Select {...p} value={preset} onChange={(e) => choosePreset(e.target.value as TunnelPreset)}>
              {(Object.keys(TUNNEL_PRESETS) as TunnelPreset[]).map((k) => (
                <option key={k} value={k}>
                  {TUNNEL_PRESETS[k].label}
                </option>
              ))}
            </Select>
          )}
        </Field>
        <Field label="Name" error={errors.name}>
          {(p) => (
            <Input {...p} value={name} maxLength={TUNNEL_LIMITS.maxNameChars * 4} autoComplete="off" onChange={(e) => (setName(e.target.value), clear("name"))} />
          )}
        </Field>
        <Field label="Local port" error={errors.localPort} hint={`Listens on ${TUNNEL_LOOPBACK} only`}>
          {(p) => (
            <span className="flex items-center gap-2">
              <Input
                {...p}
                type="number"
                min={TUNNEL_LIMITS.minLocalPort}
                max={65535}
                value={localPort}
                onChange={(e) => (setLocalPort(e.target.value), clear("localPort"))}
              />
              <Button variant="secondary" className="shrink-0" onClick={() => void suggest()}>
                Suggest free port
              </Button>
            </span>
          )}
        </Field>
        <Field label="Remote host" error={errors.remoteHost} hint="Resolved on the server; IPv4, IPv6 or a hostname">
          {(p) => (
            <Input {...p} value={remoteHost} autoComplete="off" spellCheck={false} onChange={(e) => (setRemoteHost(e.target.value), clear("remoteHost"))} />
          )}
        </Field>
        <Field label="Remote port" error={errors.remotePort}>
          {(p) => (
            <Input {...p} type="number" min={1} max={65535} value={remotePort} onChange={(e) => (setRemotePort(e.target.value), clear("remotePort"))} />
          )}
        </Field>
        <button type="submit" className="sr-only" tabIndex={-1} aria-hidden>
          Save
        </button>
      </form>
    </Dialog>
  );
}
