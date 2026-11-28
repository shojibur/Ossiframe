import { Button, DataTable, KeyValue, Metric, Mono, Notice, PageLink, Section, Toolbar, errorMessage, localTime } from "@ossiframe/ui";
import { CLASS_LABEL, SUDO_LABEL, mb, useComponentList } from "./parts";
import { preflightSelection, runPreflight, useServerEntry } from "./store";

export function PreflightPage({ serverId, connected }: { serverId: string; connected: boolean }) {
  const entry = useServerEntry(serverId);
  const { list, error: listError } = useComponentList();
  const running = entry.busy === "preflight";
  const dto = entry.preflight;
  const report = dto?.report;
  const blockers = report?.conflicts.filter((c) => c.severity === "blocker") ?? [];
  const warnings = report?.conflicts.filter((c) => c.severity === "warning") ?? [];

  return (
    <div className="flex flex-col gap-5">
      <p className="max-w-3xl text-body text-fg-muted">
        Preflight reads the server and tells you whether software can be installed. It changes nothing. The only command run with
        elevated rights is a check that passwordless sudo works. Installing needs sudo without a password, which gives this user
        root access.
      </p>
      <Toolbar>
        <Button disabled={!connected || running || !list} onClick={() => list && void runPreflight(serverId, preflightSelection(entry, list))}>
          {running ? "Running preflight…" : dto ? "Run again" : "Run preflight"}
        </Button>
        {!connected && <span className="text-body text-fg-muted">Connect to the server to run preflight.</span>}
      </Toolbar>
      {connected && !report && !running && !entry.error && (
        <p className="text-body text-fg-muted">Preflight has not run yet for this connection.</p>
      )}
      {listError && <Notice tone="error">{listError}</Notice>}
      {entry.error && entry.busy === null && !entry.plan && <Notice tone="error">{errorMessage(entry.error)}</Notice>}
      {report && dto && (
        <>
          <Section title="Result" aside={`Observed ${localTime(report.observedAt)}`}>
            {dto.canProvision ? (
              <Notice tone="info">
                Nothing is blocking. Choose what to install on{" "}
                <PageLink to="ubuntu-provisioning/software" fallback="the Software tab">
                  the Software tab
                </PageLink>
                .
              </Notice>
            ) : (
              <Notice tone="error">Installing is blocked until the problems below are fixed.</Notice>
            )}
            <div className="flex flex-wrap gap-x-10 gap-y-3">
              <Metric label="Memory" value={mb(report.totalMemMb)} />
              <Metric label="Free disk" value={mb(report.freeDiskMb)} />
            </div>
            <KeyValue
              rows={[
                ["Server class", CLASS_LABEL[report.serverClass]],
                ["Operating system", report.os],
                ["sudo", SUDO_LABEL[report.sudo]],
                ["Web sites configured", report.sites.length ? report.sites.join(", ") : "none"],
              ]}
            />
          </Section>
          {blockers.length > 0 && (
            <Section title="Problems to fix">
              <ul className="flex flex-col gap-2">
                {blockers.map((c) => (
                  <li key={c.id}>
                    <Notice tone="error">{c.message}</Notice>
                  </li>
                ))}
              </ul>
            </Section>
          )}
          {warnings.length > 0 && (
            <Section title="Warnings">
              <ul className="flex flex-col gap-2">
                {warnings.map((c) => (
                  <li key={c.id}>
                    <Notice tone="warn">{c.message}</Notice>
                  </li>
                ))}
              </ul>
            </Section>
          )}
          <Section title="Package sources">
            <DataTable
              label="Package sources"
              rows={report.packageSources.map((source, i) => ({ source, i }))}
              rowKey={(r) => String(r.i)}
              empty="No package sources were reported."
              columns={[{ key: "source", header: "Source", className: "py-1", cell: (r) => <Mono>{r.source}</Mono> }]}
            />
          </Section>
        </>
      )}
    </div>
  );
}
