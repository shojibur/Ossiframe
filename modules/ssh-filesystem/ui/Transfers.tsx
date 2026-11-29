import { useCallback, useEffect, useState } from "react";
import { filesApi, type TransferEvent, type TransferInfo, type TransferState } from "@ossiframe/client";
import { Button, DataTable, Mono, Section, Status, type Column, type StatusTone } from "@ossiframe/ui";
import { humanBytes } from "./format";

const tone: Record<TransferState, StatusTone> = {
  running: "busy",
  completed: "ok",
  cancelled: "neutral",
  failed: "error",
  interrupted: "warn",
};

function upsert(list: TransferInfo[], t: TransferInfo): TransferInfo[] {
  return list.some((x) => x.id === t.id) ? list.map((x) => (x.id === t.id ? t : x)) : [t, ...list];
}

/** Transfer list for one server: loaded once, then updated by the events of transfers this page starts. */
/** The caller remounts the page per server, so the list starts empty for each. */
export function useTransfers(serverId: string, onUploadDone: () => void) {
  const [transfers, setTransfers] = useState<TransferInfo[]>([]);

  useEffect(() => {
    let live = true;
    filesApi.transfers(serverId).then(
      (t) => live && setTransfers((cur) => t.reduce(upsert, cur)),
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [serverId]);

  /** Returns the channel handler and a function that registers the started transfer. */
  const track = useCallback(() => {
    let id: string | null = null;
    let last: { bytes: number; total: number } | null = null;
    let finished = false;
    const patch = (p: { bytes: number; total: number }) =>
      setTransfers((cur) => cur.map((x) => (x.id === id && x.state === "running" ? { ...x, ...p } : x)));
    const onEvent = (e: TransferEvent) => {
      if (e.kind === "finished") {
        finished = true;
        setTransfers((cur) => upsert(cur, e.transfer));
        if (e.transfer.kind === "upload" && e.transfer.state === "completed") onUploadDone();
      } else if (id) patch(e);
      else last = e;
    };
    const attach = (info: TransferInfo) => {
      id = info.id;
      if (finished) return;
      setTransfers((cur) => upsert(cur, info));
      if (last) patch(last);
    };
    return { onEvent, attach };
  }, [onUploadDone]);

  return { transfers, track };
}

export function TransfersSection({ transfers, onError }: { transfers: TransferInfo[]; onError: (e: unknown) => void }) {
  const columns: Column<TransferInfo>[] = [
    { key: "kind", header: "Type", cell: (t) => (t.kind === "upload" ? "Upload" : "Download") },
    { key: "name", header: "Name", cell: (t) => <span className="break-all">{t.name}</span> },
    {
      key: "progress",
      header: "Progress",
      className: "min-w-40",
      cell: (t) => {
        const pct = t.total > 0 ? Math.min(100, Math.round((t.bytes / t.total) * 100)) : t.state === "completed" ? 100 : 0;
        return (
          <div className="flex flex-col gap-1 py-1">
            <div
              role="progressbar"
              aria-label={`${t.name} progress`}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={pct}
              className="h-1.5 w-full overflow-hidden rounded-sm bg-hover"
            >
              <div className="h-full bg-accent" style={{ width: `${pct}%` }} />
            </div>
            <span className="text-label text-fg-muted tabular-nums">
              {humanBytes(t.bytes)} / {humanBytes(t.total)}
            </span>
          </div>
        );
      },
    },
    {
      key: "state",
      header: "State",
      cell: (t) => (
        <div className="flex flex-col py-1">
          <Status tone={tone[t.state]}>{t.state}</Status>
          {t.message && <span className="text-label text-fg-muted break-words">{t.message}</span>}
          {t.partialPath && (
            <span className="text-label text-fg-muted">
              Partial file left on the server: <Mono>{t.partialPath}</Mono>
            </span>
          )}
        </div>
      ),
    },
    {
      key: "actions",
      header: <span className="sr-only">Actions</span>,
      cell: (t) =>
        t.state === "running" && (
          <Button size="sm" variant="secondary" onClick={() => filesApi.cancel(t.id).catch(onError)}>
            Cancel
          </Button>
        ),
    },
  ];
  return (
    <Section title="Transfers" aside="This session">
      <DataTable label="Transfers" columns={columns} rows={transfers} rowKey={(t) => t.id} empty="No transfers yet." />
    </Section>
  );
}
