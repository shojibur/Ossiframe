import { useEffect, useState } from "react";
import { Button, DataTable, EmptyState, Mono, Notice, PageLink, Section, errorMessage, localTime } from "@ossiframe/ui";
import { OperationStateBadge } from "./parts";
import { loadHistory, showOperation, useServerEntry } from "./store";

/** Past operations for this server, from local storage. Survives profile removal. */
export function HistoryPage({ serverId }: { serverId: string; connected: boolean }) {
  const entry = useServerEntry(serverId);
  const [open, setOpen] = useState<string | null>(null);

  useEffect(() => {
    void loadHistory(serverId);
  }, [serverId]);

  const detail = entry.operation && entry.operation.id === open ? entry.operation : null;

  return (
    <div className="flex flex-col gap-4">
      {entry.error && <Notice tone="error">{errorMessage(entry.error)}</Notice>}
      {entry.history.length === 0 ? (
        <EmptyState title="No operations yet" description="Plans you approve are listed here." />
      ) : (
        <DataTable
          label="Operation history"
          rows={entry.history}
          rowKey={(h) => h.id}
          columns={[
            { key: "created", header: "Created", cell: (h) => localTime(h.createdAt) },
            { key: "state", header: "State", cell: (h) => <OperationStateBadge state={h.state} /> },
            { key: "finished", header: "Finished", cell: (h) => (h.finishedAt ? localTime(h.finishedAt) : "Not finished") },
            { key: "error", header: "Error", className: "py-1 break-words", cell: (h) => h.error ?? "" },
            {
              key: "details",
              header: <span className="sr-only">Details</span>,
              align: "right",
              cell: (h) => (
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={() => {
                    setOpen(h.id);
                    showOperation(serverId, h.id);
                  }}
                >
                  Details
                </Button>
              ),
            },
          ]}
        />
      )}
      {detail && (
        <Section title="Recorded details">
          <div className="flex flex-col gap-1">
            <span className="text-label text-fg-muted">Plan digest (SHA-256)</span>
            <Mono>{detail.planDigest}</Mono>
          </div>
          <p className="text-body text-fg">
            Server at the time: {detail.server.name} ({detail.server.user}@{detail.server.host}:{detail.server.port})
            {detail.serverId === null && " (the server profile was removed)"}
          </p>
          {detail.resolution && (
            <p className="text-body text-fg">
              Closed after inspection on {localTime(detail.resolution.decidedAt)}: {detail.resolution.decision}
            </p>
          )}
          {detail.events.length > 0 && (
            <ul className="space-y-1">
              {detail.events.map((e, i) => (
                <li key={i} className="text-label text-fg">
                  <span className="text-fg-muted">{localTime(e.at)}</span> {e.kind}
                  {e.fromState && e.toState ? `: ${e.fromState} to ${e.toState}` : ""}
                  {e.unitName ? ` (${e.unitName})` : ""}
                  {e.detail ? `. ${e.detail}` : ""}
                </li>
              ))}
            </ul>
          )}
          <p className="text-label text-fg-muted">
            Open{" "}
            <PageLink to="ubuntu-provisioning/operation" fallback="the Operation tab">
              the Operation tab
            </PageLink>{" "}
            for steps, logs and verification.
          </p>
        </Section>
      )}
    </div>
  );
}
