import { useEffect, useState } from "react";
import { appsApi, toIpcError, type AppDto, type HttpsStatusDto } from "@ossiframe/client";
import { Button, Checkbox, Field, Input, KeyValue, Mono, Notice, errorMessage } from "@ossiframe/ui";
import type { Review } from "./AppDetail";
import { setView } from "./store";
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
      {app.state === "removed" ? (
        <ForgetRecord app={app} />
      ) : (
        <>
          <HttpsSection app={app} connected={connected} onReview={onReview} />
          <DangerZone app={app} connected={connected} onReview={onReview} />
        </>
      )}
    </div>
  );
}
/** A removed application is only a local record. Deleting it does not touch the server. */
function ForgetRecord({ app }: { app: AppDto }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  async function forget() {
    setBusy(true);
    setError(null);
    try {
      await appsApi.forget(app.id);
      setView(app.serverId, { kind: "list" });
    } catch (e) {
      setError(errorMessage(toIpcError(e)));
      setBusy(false);
    }
  }
  return (
    <Section title="Removed application">
      {error && <Notice tone="error">{error}</Notice>}
      <p className="text-body text-fg">
        This application was removed from the server. Ossiframe keeps its record, with its releases, so you can still read what was
        deployed. Delete the record to take it off the list. The server is not contacted, and the operation history is kept.
      </p>
      <div>
        <Button variant="danger" disabled={busy} onClick={() => void forget()}>
          {busy ? "Deleting…" : "Delete this record"}
        </Button>
      </div>
    </Section>
  );
}
/**
 * Let's Encrypt certificate, HTTPS site and redirect for the application's domain. Everything
 * runs as a reviewed plan. Certbot is installed in the plan when the server has none.
 */
function HttpsSection({ app, connected, onReview }: { app: AppDto; connected: boolean; onReview: Review }) {
  const [email, setEmail] = useState("");
  const [hsts, setHsts] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [status, setStatus] = useState<HttpsStatusDto | null>(null);
  const usable = app.state === "active" || app.state === "awaitingDeploy" || app.state === "failed";
  useEffect(() => {
    let gone = false;
    if (app.https && connected) {
      appsApi.httpsStatus(app.id).then(
        (s) => !gone && setStatus(s),
        () => !gone && setStatus(null),
      );
    }
    return () => {
      gone = true;
    };
  }, [app.id, app.https, connected]);

  async function review(enable: boolean) {
    setBusy(true);
    setError(null);
    try {
      const dto = enable ? await appsApi.enableHttpsPlan(app.id, email.trim(), hsts) : await appsApi.disableHttpsPlan(app.id);
      onReview(dto, {
        action: enable ? "Enable HTTPS" : "Disable HTTPS",
        slug: app.slug,
        appId: app.id,
        rows: [
          ["Domain", app.domain],
          ...(enable
            ? ([
                ["Certificate authority", "Let's Encrypt, contacted by the server"],
                ["Contact email", email.trim()],
                ["Strict-Transport-Security", hsts ? "Sent" : "Not sent"],
              ] as [string, string][])
            : ([["Certificate", "Kept on the server"]] as [string, string][])),
        ],
        creates: [],
        database: false,
      });
    } catch (e) {
      setError(errorMessage(toIpcError(e)));
    }
    setBusy(false);
  }
  return (
    <Section title="HTTPS">
      {error && <Notice tone="error">{error}</Notice>}
      {app.https ? (
        <>
          <KeyValue
            rows={[
              ["Address", <Mono key="a">https://{app.domain}</Mono>],
              ["Certificate ends", (connected ? status?.expires : null) ?? (connected ? status?.note : null) ?? (connected ? "Reading…" : "Connect to read")],
            ]}
          />
          <p className="text-label text-fg-muted">
            Certbot renews the certificate by itself before it ends. Disabling HTTPS serves the site over HTTP again and keeps the
            certificate on the server. Removing the application deletes it.
          </p>
          <div className="flex flex-wrap items-center gap-3">
            <Button disabled={!connected || busy || !usable} onClick={() => void review(false)}>
              {busy ? "Preparing plan…" : "Disable HTTPS"}
            </Button>
            {!connected && <span className="text-body text-fg-muted">Connect to the server first.</span>}
          </div>
        </>
      ) : (
        <>
          <p className="text-body text-fg">
            The site is served over HTTP only. Enabling HTTPS gets a free Let&apos;s Encrypt certificate for <Mono>{app.domain}</Mono>,
            serves the site over HTTPS and redirects HTTP to it. The domain must already point to this server, and ports 80 and 443 must
            be open in your hosting provider&apos;s console.
          </p>
          <Field label="Contact email" hint="Let's Encrypt sends expiry notices here. Approving the plan accepts the Let's Encrypt subscriber agreement.">
            {(p) => (
              <Input {...p} type="email" value={email} autoComplete="off" onChange={(e) => setEmail(e.target.value)} placeholder="you@example.com" />
            )}
          </Field>
          <Checkbox
            label="Also send Strict-Transport-Security (browsers will refuse HTTP for this domain for a year; hard to undo)"
            checked={hsts}
            onChange={(e) => setHsts(e.target.checked)}
          />
          <p className="text-label text-fg-muted">
            Shared names such as sslip.io may be refused or rate limited by Let&apos;s Encrypt. A domain you own is the supported case.
            Certbot is installed from the Ubuntu archive if the server does not have it.
          </p>
          <div className="flex flex-wrap items-center gap-3">
            <Button disabled={!connected || busy || !usable || email.trim() === ""} onClick={() => void review(true)}>
              {busy ? "Preparing plan…" : "Review HTTPS plan"}
            </Button>
            {!connected && <span className="text-body text-fg-muted">Connect to the server first.</span>}
          </div>
        </>
      )}
    </Section>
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
