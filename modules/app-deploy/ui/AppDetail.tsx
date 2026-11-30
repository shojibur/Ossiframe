import { useEffect, useState, type ReactNode } from "react";
import {
  appsApi,
  provisioningApi,
  toIpcError,
  type AppDto,
  type OperationSummaryDto,
  type PlanDto,
  type ReleaseDto,
} from "@ossiframe/client";
import {
  AssistButton,
  Badge,
  Button,
  Checkbox,
  ErrorState,
  Field,
  Input,
  KeyValue,
  LoadingState,
  Metric,
  Mono,
  Notice,
  PageLink,
  Tabs,
  errorMessage,
  icons,
  localTime,
  tabPanelId,
} from "@ossiframe/ui";
import { ApprovePlanDialog, type PlanSummary } from "./ApprovePlanDialog";
import { DeployKeyCard } from "./DeployKeyCard";
import { EnvTab } from "./EnvTab";
import { ReleasesTab, previousRelease, rollbackSummary } from "./ReleasesTab";
import { RepositoryTab } from "./RepositoryTab";
import { SettingsTab } from "./SettingsTab";
import { AppStateBadge, OperationBadge, Section, TYPE_LABEL, releaseDate, releaseTime } from "./parts";
import { setView } from "./store";

type Tab = "overview" | "deploy" | "repository" | "releases" | "environment" | "settings";
const TABS: [Tab, string][] = [
  ["overview", "Overview"],
  ["deploy", "Deploy"],
  ["repository", "Repository"],
  ["releases", "Releases"],
  ["environment", "Environment"],
  ["settings", "Settings"],
];

/** Passed to each tab so every change goes through the same review and approval dialog. */
export type Review = (dto: PlanDto, summary: PlanSummary) => void;

/** Newest application operation for this app. Looks at the few most recent ones only. */
async function findLastOperation(serverId: string, appId: string): Promise<OperationSummaryDto | null> {
  const list = (await provisioningApi.listOperations(serverId, 50))
    .filter((o) => o.kind === "app-deploy")
    .sort((a, b) => b.createdAt.localeCompare(a.createdAt))
    .slice(0, 8);
  for (const o of list) {
    const detail = await provisioningApi.getOperation(o.id);
    if (detail.plan?.target.appId === appId) return o;
  }
  return null;
}

/** Opens the site in the default browser. The backend builds the address from the stored domain. */
function VisitButton({ appId }: { appId: string }) {
  const [error, setError] = useState<string | null>(null);
  return (
    <>
      <Button size="sm" variant="ghost" onClick={() => void appsApi.openSite(appId).then(() => setError(null), (e: unknown) => setError(errorMessage(toIpcError(e))))}>
        Visit
      </Button>
      {error && <span className="text-label text-danger">{error}</span>}
    </>
  );
}

export function AppDetail({ serverId, appId, connected }: { serverId: string; appId: string; connected: boolean }) {
  const [app, setApp] = useState<AppDto | null>(null);
  const [releases, setReleases] = useState<ReleaseDto[]>([]);
  const [lastOp, setLastOp] = useState<OperationSummaryDto | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [tab, setTab] = useState<Tab>("overview");
  const [review, setReview] = useState<{ dto: PlanDto; summary: PlanSummary } | null>(null);

  // The screen is remounted when an operation ends and the user returns, so this
  // reloads the app and its releases (the environment tab loads its own data).
  useEffect(() => {
    let gone = false;
    Promise.all([appsApi.get(appId), appsApi.listReleases(appId)]).then(
      ([a, r]) => {
        if (gone) return;
        setApp(a);
        setReleases(r);
        setError(null);
      },
      (e: unknown) => !gone && setError(errorMessage(toIpcError(e))),
    );
    findLastOperation(serverId, appId).then(
      (o) => !gone && setLastOp(o),
      () => !gone && setLastOp(null),
    );
    return () => {
      gone = true;
    };
  }, [appId, serverId]);

  const back = () => setView(serverId, { kind: "list" });
  if (!app) {
    return (
      <div className="flex flex-col gap-3">
        <div>
          <BackLink onClick={back} />
        </div>
        {error && <ErrorState title="Could not load the application" message={error} />}
        {!error && <LoadingState label="Loading application…" />}
      </div>
    );
  }

  const onReview: Review = (dto, summary) => setReview({ dto, summary });
  const cur = app.currentRelease;
  const verifyFailed = isVerifyFailed(app, lastOp);
  const needsDiagnosis = verifyFailed || lastOp?.state === "failed" || lastOp?.state === "unknownOutcome";
  return (
    <div className="flex max-w-4xl flex-col gap-4">
      <div className="flex flex-col gap-2">
        <div>
          <BackLink onClick={back} />
        </div>
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="flex min-w-0 flex-col gap-1">
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
              <h2 className="text-title font-semibold text-fg">{app.slug}</h2>
              <Badge>{TYPE_LABEL[app.appType] ?? app.appType}</Badge>
              <AppStateBadge state={app.state} />
            </div>
            <Mono className="text-fg-muted">{app.domain}</Mono>
          </div>
          <div className="flex flex-wrap items-center gap-1.5">
            {needsDiagnosis && (
              <AssistButton serverId={serverId} context={{ kind: "app", appId: app.id }} label={`Application ${app.slug}`}>
                Diagnose failure
              </AssistButton>
            )}
            <AssistButton serverId={serverId} context={{ kind: "app", appId: app.id }} label={`Application ${app.slug}`}>
              Ask about this app
            </AssistButton>
            <Button size="sm" onClick={() => setTab("deploy")}>
              {cur ? "Deploy" : "Deploy…"}
            </Button>
          </div>
        </div>
      </div>
      {error && <Notice tone="error">{error}</Notice>}
      <div className="border-b border-border">
        <Tabs
          label="Application"
          idPrefix="app-detail"
          tabs={TABS.map(([id, label]) => ({ id, label }))}
          value={tab}
          onChange={(id) => setTab(id as Tab)}
        />
      </div>
      <div role="tabpanel" id={tabPanelId("app-detail", tab)} aria-labelledby={`app-detail-tab-${tab}`} className="flex flex-col gap-5">
      {tab === "overview" && <Overview app={app} releases={releases} lastOp={lastOp} onReview={onReview} connected={connected} />}
      {tab === "deploy" && <DeployTab app={app} connected={connected} onReview={onReview} />}
      {tab === "repository" && <RepositoryTab app={app} connected={connected} onReview={onReview} onSaved={setApp} />}
      {tab === "releases" && <ReleasesTab app={app} releases={releases} connected={connected} onReview={onReview} />}
      {tab === "environment" && <EnvTab app={app} connected={connected} onReview={onReview} />}
      {tab === "settings" && <SettingsTab app={app} connected={connected} onReview={onReview} />}
      {review && (
        <ApprovePlanDialog
          serverId={serverId}
          dto={review.dto}
          summary={review.summary}
          connected={connected}
          onClose={() => setReview(null)}
        />
      )}
      </div>
    </div>
  );
}

function BackLink({ onClick }: { onClick: () => void }) {
  return (
    <Button variant="ghost" size="sm" className="-ml-2" onClick={onClick}>
      <icons.ArrowLeft aria-hidden size={14} />
      Applications
    </Button>
  );
}

/** The switch happened, then a check failed: the new release is live and the app is marked failed. */
function isVerifyFailed(app: AppDto, lastOp: OperationSummaryDto | null): boolean {
  const cur = app.currentRelease;
  return app.state === "failed" && cur !== null && lastOp?.state === "failed" && cur.operationId === lastOp.id;
}

function Overview({
  app,
  releases,
  lastOp,
  onReview,
  connected,
}: {
  app: AppDto;
  releases: ReleaseDto[];
  lastOp: OperationSummaryDto | null;
  onReview: Review;
  connected: boolean;
}) {
  const cur = app.currentRelease;
  const prev = previousRelease(releases, cur?.id ?? null);
  const verifyFailed = isVerifyFailed(app, lastOp);
  const deployed = releaseDate(cur?.id);
  return (
    <div className="flex flex-col gap-5">
      {lastOp?.state === "unknownOutcome" && (
        <Notice tone="warn">
          The last operation ({localTime(lastOp.createdAt)}) has an unknown outcome. It may still be running on the server.
          Ossiframe lost track of it and did not retry it. Open{" "}
          <PageLink to="ubuntu-provisioning/operation">Provisioning → Operation</PageLink> to use Reconcile, or choose "Mark
          resolved" after you inspect the server. Deploys and changes stay blocked until it is resolved.
        </Notice>
      )}
      {verifyFailed && prev && (
        <RollbackPrompt app={app} previous={prev} connected={connected} onReview={onReview} />
      )}
      {app.state === "failed" && !verifyFailed && lastOp?.state !== "unknownOutcome" && (
        <Notice tone="warn">
          This application needs attention. Check the last operation in{" "}
          <PageLink to="ubuntu-provisioning/operation">Provisioning → Operation</PageLink> or{" "}
          <PageLink to="ubuntu-provisioning/history">Provisioning → History</PageLink> to see what failed.
        </Notice>
      )}
      <div className="grid grid-cols-1 gap-x-8 gap-y-4 sm:grid-cols-3">
        <Metric
          label="Current release"
          value={cur ? (cur.commitSha ? <span className="font-mono">{cur.commitSha.slice(0, 7)}</span> : "Unknown commit") : "None"}
          sub={cur ? `Branch ${cur.branch}` : "Nothing deployed yet"}
        />
        <Metric
          label="Last deploy"
          value={deployed ? deployed.toLocaleDateString() : cur ? "Unknown" : "Never"}
          sub={deployed ? deployed.toLocaleTimeString() : undefined}
        />
        <Metric label="Database" value={app.hasDatabase ? "Yes" : "No"} sub={app.hasDatabase ? "Included" : "Not included"} />
      </div>
      <Section title="Application">
        <KeyValue
          rows={[
            [
              "Address",
              <span key="d" className="flex flex-wrap items-center gap-2">
                <Mono>
                  {app.https ? "https" : "http"}://{app.domain}
                </Mono>
                {app.state !== "removed" && <VisitButton appId={app.id} />}
              </span>,
            ],
            ["Type", TYPE_LABEL[app.appType] ?? app.appType],
            ["State", <AppStateBadge key="s" state={app.state} />],
            ["Repository", <Mono key="r">{app.repoUrl}</Mono>],
            ["Database", app.hasDatabase ? "Yes, included" : "No"],
            [
              "Last operation",
              lastOp ? (
                <span key="o" className="flex flex-wrap items-center gap-2">
                  <OperationBadge state={lastOp.state} />
                  <span className="text-label text-fg-muted">{localTime(lastOp.createdAt)}</span>
                </span>
              ) : (
                "None yet"
              ),
            ],
          ]}
        />
        {app.hasDatabase && (
          <p className="text-label text-fg-muted">
            The database password is kept only in the application's .env file on the server. Ossiframe never shows it.
          </p>
        )}
      </Section>
      <Section title="Current release">
        {cur ? (
          <KeyValue
            rows={[
              ["Release", <Mono key="i">{cur.id}</Mono>],
              ["Commit", cur.commitSha ? <Mono key="c">{cur.commitSha.slice(0, 7)}</Mono> : "unknown"],
              ["Branch", cur.branch],
              ["Deployed", releaseTime(cur.id)],
            ]}
          />
        ) : (
          <p className="text-body text-fg-muted">Nothing is deployed yet. Open the Deploy tab to put the site online.</p>
        )}
      </Section>
    </div>
  );
}

/** Primary action after a deploy whose checks failed after the switch. */
function RollbackPrompt({
  app,
  previous,
  connected,
  onReview,
}: {
  app: AppDto;
  previous: ReleaseDto;
  connected: boolean;
  onReview: Review;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  async function go() {
    setBusy(true);
    setError(null);
    try {
      onReview(await appsApi.rollbackPlan(app.id, previous.id), rollbackSummary(app, previous));
    } catch (e) {
      setError(errorMessage(toIpcError(e)));
    }
    setBusy(false);
  }
  return (
    <Notice tone="warn">
      <div className="flex flex-col gap-2">
        <span className="font-medium">Verification failed. Roll back to the previous release?</span>
        <span>
          The new release is live but a check failed afterwards. Ossiframe does not roll back by itself. The previous release is{" "}
          <Mono>{previous.id}</Mono>.
        </span>
        {error && <span className="text-danger">{error}</span>}
        <div>
          <Button disabled={!connected || busy} onClick={() => void go()}>
            {busy ? "Preparing plan…" : "Roll back to previous release"}
          </Button>
        </div>
      </div>
    </Notice>
  );
}

function DeployTab({ app, connected, onReview }: { app: AppDto; connected: boolean; onReview: Review }) {
  const [branch, setBranch] = useState("");
  const [migrate, setMigrate] = useState(false);
  const [planning, setPlanning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const canMigrate = app.appType === "laravel" && app.hasDatabase;
  const never = app.currentRelease === null;

  async function deploy() {
    setPlanning(true);
    setError(null);
    const override = branch.trim();
    const useBranch = override === "" ? null : override;
    try {
      const dto = await appsApi.redeployPlan(app.id, useBranch, canMigrate && migrate);
      onReview(dto, {
        action: "Deploy",
        slug: app.slug,
        appId: app.id,
        rows: [
          ["Domain", app.domain],
          ["Repository", `${app.repoUrl} (branch ${useBranch ?? app.repoBranch})`],
          ["Database migrations", canMigrate ? (migrate ? "Run" : "Not run") : "Not applicable"],
        ],
        creates: [],
        database: false,
      });
    } catch (e) {
      setError(errorMessage(toIpcError(e)));
    }
    setPlanning(false);
  }

  const options: ReactNode = (
    <div className="flex flex-col gap-3">
      <Field label="Branch (optional)" hint={`Leave empty to use ${app.repoBranch}. This applies to this deploy only.`}>
        {(p) => <Input {...p} value={branch} placeholder={app.repoBranch} onChange={(e) => setBranch(e.target.value)} />}
      </Field>
      {canMigrate && (
        <div className="flex flex-col gap-1">
          <Checkbox label="Run database migrations" checked={migrate} onChange={(e) => setMigrate(e.target.checked)} />
          <Notice tone="warn">
            Migrations change your database and cannot be undone by a rollback. Leave this off unless you need them.
          </Notice>
        </div>
      )}
    </div>
  );

  return (
    <div className="flex flex-col gap-5">
      {error && <Notice tone="error">{error}</Notice>}
      {app.needsDeployKey && never ? (
        <>
          {options}
          <DeployKeyCard appId={app.id} connected={connected} onDeploy={() => void deploy()} deploying={planning} />
        </>
      ) : (
        <Section title="Deploy">
          <p className="text-body">
            {never
              ? "The application is set up. Deploy to fetch the code from the repository and put the site online."
              : "Fetch the latest code from the repository and switch the site to the new release. The previous release is kept for rollback."}
          </p>
          {options}
          <div className="flex flex-wrap items-center gap-3">
            <Button disabled={!connected || planning} onClick={() => void deploy()}>
              {planning ? "Preparing plan…" : "Deploy now"}
            </Button>
            {!connected && <span className="text-body text-fg-muted">Connect to the server first.</span>}
          </div>
        </Section>
      )}
    </div>
  );
}
