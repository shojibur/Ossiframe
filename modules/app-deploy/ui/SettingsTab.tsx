import { useState } from "react";
import { appsApi, toIpcError, type AppDto } from "@ossiframe/client";
import { Button, Checkbox, Field, Input, KeyValue, Mono, Notice, errorMessage } from "@ossiframe/ui";
import type { Review } from "./AppDetail";
import { Section, TYPE_LABEL } from "./parts";
/** Read-only summary, then the removal flow in a separate danger zone. */
export function SettingsTab({ app, connected, onReview }: { app: AppDto; connected: boolean; onReview: Review }) {
  return (
    <div className="flex flex-col gap-6">
      <Section title="Settings">
        <KeyValue
          rows={[
            ["Short name (slug)", <Mono key="s">{app.slug}</Mono>],
            ["Type", TYPE_LABEL[app.appType] ?? app.appType],
            ["Domain", <Mono key="d">{app.domain}</Mono>],
            ["Database", app.hasDatabase ? "Yes, included" : "No"],
          ]}
        />
        <p className="text-label text-fg-muted">
          The short name cannot be changed. The repository and branch are on the Repository tab, and environment variables are on the
          Environment tab.
        </p>
      </Section>
      <DangerZone app={app} connected={connected} onReview={onReview} />
    </div>
  );
}
function DangerZone({ app, connected, onReview }: { app: AppDto; connected: boolean; onReview: Review }) {
  const [dropDb, setDropDb] = useState(false);
  const [delFiles, setDelFiles] = useState(false);
  const [typed, setTyped] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const permanent = dropDb || delFiles;
  const confirmed = !permanent || typed === app.slug;
  async function remove() {
    setBusy(true);
    setError(null);
    try {
      const dto = await appsApi.removePlan(app.id, dropDb, delFiles);
      onReview(dto, {
        action: "Remove application",
        slug: app.slug,
        appId: app.id,
        rows: [
          ["Domain", app.domain],
          ["Database", dropDb ? "Dropped, with its user (permanent)" : app.hasDatabase ? "Kept" : "None"],
          ["Files and Linux user", delFiles ? "Deleted (permanent)" : "Kept"],
        ],
        creates: [],
        database: false,
        returnToList: true,
      });
    } catch (e) {
      setError(errorMessage(toIpcError(e)));
    }
    setBusy(false);
  }
  return (
    <section aria-labelledby="danger-zone" className="flex flex-col gap-3 rounded-md border border-danger/50 p-4">
      <h2 id="danger-zone" className="text-section font-semibold text-danger">
        Danger zone
      </h2>
      <h3 className="text-body font-semibold text-fg">Remove application</h3>
      {error && <Notice tone="error">{error}</Notice>}
      <p className="text-body text-fg">
        By default, removing stops the site and the PHP-FPM pool and deletes their configuration. The application's files, its Linux
        user and its database are kept, so nothing is lost. You can remove them too with the options below.
      </p>
      {app.hasDatabase ? (
        <Checkbox label="Also drop the database and its user (permanent)" checked={dropDb} onChange={(e) => setDropDb(e.target.checked)} />
      ) : (
        <p className="text-label text-fg-muted">This application has no database.</p>
      )}
      <Checkbox
        label="Also delete the application files and Linux user (permanent)"
        checked={delFiles}
        onChange={(e) => setDelFiles(e.target.checked)}
      />
      {permanent && (
        <>
          <Notice tone="warn">These options cannot be undone. Make sure you have a backup of anything you need.</Notice>
          <Field label={`Type ${app.slug} to confirm`}>
            {(p) => <Input {...p} value={typed} autoComplete="off" onChange={(e) => setTyped(e.target.value)} />}
          </Field>
        </>
      )}
      <div className="flex flex-wrap items-center gap-3">
        <Button variant="danger" disabled={!connected || busy || !confirmed} onClick={() => void remove()}>
          {busy ? "Preparing plan…" : "Remove application"}
        </Button>
        {!connected && <span className="text-body text-fg-muted">Connect to the server first.</span>}
      </div>
    </section>
  );
}
