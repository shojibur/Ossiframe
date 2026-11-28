import { useState } from "react";
import {
  appsApi,
  toIpcError,
  type AccessCheckDto,
  type AccessResult,
  type AppDto,
} from "@ossiframe/client";
import {
  Button,
  Field,
  Input,
  KeyValue,
  Mono,
  Notice,
  StatusBadge,
  errorMessage,
  type Tone,
} from "@ossiframe/ui";
import type { Review } from "./AppDetail";
import { DeployKeyCard } from "./DeployKeyCard";
import { Section, releaseTime } from "./parts";

const ACCESS: Record<AccessResult, [Tone, string]> = {
  ok: ["ok", "Access OK"],
  authDenied: ["error", "Key not added yet / access denied"],
  branchMissing: ["error", "Branch not found"],
  repoNotFound: ["error", "Repository not found"],
  hostKeyFailed: ["error", "Host key check failed"],
  unreachable: ["warn", "Unreachable"],
  privateHttps: ["error", "Private HTTPS repository (not supported)"],
  failed: ["warn", "Check failed"],
};

interface Check {
  at: Date;
  repoUrl: string;
  branch: string;
  result: AccessCheckDto;
}

// Last check per app. Memory only, so it survives switching tabs but not a restart.
const lastChecks = new Map<string, Check>();

/**
 * Compares the branch head with the deployed commit. Different ids do not
 * mean the remote is newer: the branch may also have been reset or rewound,
 * and `ls-remote` gives no history to tell. Both ids are needed.
 */
export function updateStatus(
  remote: string | null,
  deployed: string | null,
): "upToDate" | "differs" | "unknown" {
  if (!remote || !deployed) return "unknown";
  return remote === deployed ? "upToDate" : "differs";
}

export function RepositoryTab({
  app,
  connected,
  onReview,
  onSaved,
}: {
  app: AppDto;
  connected: boolean;
  onReview: Review;
  onSaved: (app: AppDto) => void;
}) {
  const stored = lastChecks.get(app.id);
  // A check belongs to the URL and branch it was run against.
  const check =
    stored && stored.repoUrl === app.repoUrl && stored.branch === app.repoBranch
      ? stored
      : null;
  const [, setTick] = useState(0);
  const [checking, setChecking] = useState(false);
  const [checkError, setCheckError] = useState<string | null>(null);
  const [url, setUrl] = useState(app.repoUrl);
  const [branch, setBranch] = useState(app.repoBranch);
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const [showKey, setShowKey] = useState(false);
  const [planning, setPlanning] = useState(false);
  const [deployError, setDeployError] = useState<string | null>(null);

  const ssh = app.needsDeployKey;
  const cur = app.currentRelease;
  const busyState = app.state === "deploying" || app.state === "provisioning";
  const accessOk = check?.result.passed === true;
  const dirty = url.trim() !== app.repoUrl || branch.trim() !== app.repoBranch;
  const update = check
    ? updateStatus(check.result.remoteCommit, check.result.deployedCommit)
    : "unknown";

  async function runCheck() {
    setChecking(true);
    setCheckError(null);
    try {
      const result = await appsApi.checkAccess(app.id);
      lastChecks.set(app.id, {
        at: new Date(),
        repoUrl: app.repoUrl,
        branch: app.repoBranch,
        result,
      });
    } catch (e) {
      // A failed check must not leave an older result (for example "Access OK") on screen.
      lastChecks.delete(app.id);
      setCheckError(errorMessage(toIpcError(e)));
    }
    setChecking(false);
    setTick((t) => t + 1);
  }

  async function save() {
    setSaving(true);
    setSaveError(null);
    setSaved(false);
    try {
      const next = await appsApi.updateRepo(app.id, url.trim(), branch.trim());
      lastChecks.delete(app.id);
      setUrl(next.repoUrl);
      setBranch(next.repoBranch);
      setSaved(true);
      onSaved(next);
    } catch (e) {
      setSaveError(errorMessage(toIpcError(e)));
    }
    setSaving(false);
  }

  async function deployLatest() {
    setPlanning(true);
    setDeployError(null);
    try {
      const dto = await appsApi.redeployPlan(app.id, null, false);
      onReview(dto, {
        action: "Deploy",
        slug: app.slug,
        appId: app.id,
        rows: [
          ["Domain", app.domain],
          ["Repository", `${app.repoUrl} (branch ${app.repoBranch})`],
          ["Database migrations", "Not run"],
        ],
        creates: [],
        database: false,
      });
    } catch (e) {
      setDeployError(errorMessage(toIpcError(e)));
    }
    setPlanning(false);
  }

  const [tone, label] = check
    ? ACCESS[check.result.result]
    : (["neutral", "Not checked"] as [Tone, string]);
  // Unsaved settings would not be used by the plan, so deploying waits for Save.
  const deployBlocked =
    !connected || planning || busyState || dirty || (ssh && !accessOk);

  return (
    <div className="flex flex-col gap-5">
      <Section title="Repository">
        <KeyValue
          rows={[
            ["URL", <Mono key="u">{app.repoUrl}</Mono>],
            ["Access", ssh ? "Private (SSH deploy key)" : "Public (HTTPS)"],
            ["Host", <Mono key="h">{app.repoHost}</Mono>],
            ["Branch", <Mono key="b">{app.repoBranch}</Mono>],
          ]}
        />
      </Section>

      <Section title="Settings">
        {saveError && <Notice tone="error">{saveError}</Notice>}
        {saved && !saveError && (
          <Notice tone="info">
            Saved. Nothing was sent to the server. The next deploy uses these
            settings.
          </Notice>
        )}
        <Field
          label="Repository URL"
          hint="Changing between HTTPS and SSH, or to another host, is not possible here. Create a new application for that."
        >
          {(p) => (
            <Input
              {...p}
              value={url}
              onChange={(e) => setUrl(e.target.value)}
            />
          )}
        </Field>
        <Field label="Branch">
          {(p) => (
            <Input
              {...p}
              value={branch}
              onChange={(e) => setBranch(e.target.value)}
            />
          )}
        </Field>
        <div className="flex flex-wrap items-center gap-2">
          <Button
            disabled={
              !dirty || saving || url.trim() === "" || branch.trim() === ""
            }
            onClick={() => void save()}
          >
            {saving ? "Saving…" : "Save"}
          </Button>
          {dirty && (
            <Button
              variant="ghost"
              disabled={saving}
              onClick={() => {
                setUrl(app.repoUrl);
                setBranch(app.repoBranch);
                setSaveError(null);
              }}
            >
              Undo
            </Button>
          )}
        </div>
      </Section>

      <Section title="Authentication">
        {ssh ? (
          <>
            <p className="text-body">
              This repository is read with a deploy key that Ossiframe created
              on the server. Add its public key to the repository as a read-only
              deploy key. The private key never leaves the server, and your
              personal SSH key is never used.
            </p>
            {showKey ? (
              <DeployKeyCard
                appId={app.id}
                connected={connected}
                onDeploy={() => undefined}
                deploying={false}
                keyOnly
              />
            ) : (
              <div className="flex flex-wrap items-center gap-3">
                <Button
                  variant="secondary"
                  disabled={!connected}
                  onClick={() => setShowKey(true)}
                >
                  Show deploy key
                </Button>
                {!connected && (
                  <span className="text-body text-fg-muted">
                    Connect to the server first.
                  </span>
                )}
              </div>
            )}
          </>
        ) : (
          <p className="text-body">
            Public repository, no key needed. Private HTTPS repositories are not
            supported; use the SSH URL with a deploy key.
          </p>
        )}
        <div className="flex flex-col gap-2">
          <div className="flex flex-wrap items-center gap-3">
            <Button
              variant="secondary"
              disabled={!connected || checking}
              onClick={() => void runCheck()}
            >
              {checking ? "Testing…" : "Test access"}
            </Button>
            <StatusBadge tone={tone}>{label}</StatusBadge>
            {check && (
              <span className="text-label text-fg-muted">
                Last checked {check.at.toLocaleString()}
              </span>
            )}
          </div>
          {checkError && <Notice tone="error">{checkError}</Notice>}
          {check && !accessOk && (
            <p className="text-body text-fg-muted">
              {check.result.message}
            </p>
          )}
        </div>
      </Section>

      <Section title="Commits">
        <KeyValue
          rows={[
            [
              "Deployed commit",
              cur ? (
                <span key="d">
                  {cur.commitSha ? (
                    <Mono>{cur.commitSha.slice(0, 7)}</Mono>
                  ) : (
                    "unknown"
                  )}{" "}
                  on {cur.branch}, deployed {releaseTime(cur.id)}
                </span>
              ) : (
                "Nothing deployed yet"
              ),
            ],
            [
              "Latest remote commit",
              check?.result.remoteCommit ? (
                <span key="r">
                  <Mono>{check.result.remoteCommit.slice(0, 7)}</Mono> on{" "}
                  {app.repoBranch}
                </span>
              ) : (
                "Not checked"
              ),
            ],
            [
              "Status",
              update === "upToDate" ? (
                <StatusBadge key="s" tone="ok">
                  Up to date
                </StatusBadge>
              ) : update === "differs" ? (
                <StatusBadge key="s" tone="warn">
                  Differs from deployed
                </StatusBadge>
              ) : (
                <StatusBadge key="s" tone="neutral">
                  Unknown
                </StatusBadge>
              ),
            ],
          ]}
        />
        {update === "differs" && (
          <p className="text-body text-fg-muted">
            The branch now points at a different commit than the one deployed.
            Usually that means new commits, but the branch may also have been
            reset or rewound. Review the commit on the Git host before
            deploying.
          </p>
        )}
        <div className="flex flex-wrap items-center gap-3">
          <Button
            variant="secondary"
            disabled={!connected || checking}
            onClick={() => void runCheck()}
          >
            {checking ? "Checking…" : "Check for updates"}
          </Button>
          {check && (
            <span className="text-label text-fg-muted">
              Last checked {check.at.toLocaleString()}
            </span>
          )}
        </div>
        <p className="text-label text-fg-muted">
          Ossiframe contacts the Git host only when you click. It does not check
          in the background.
        </p>
        {deployError && <Notice tone="error">{deployError}</Notice>}
        <div className="flex flex-wrap items-center gap-3">
          <Button disabled={deployBlocked} onClick={() => void deployLatest()}>
            {planning ? "Preparing plan…" : "Deploy latest"}
          </Button>
          {dirty ? (
            <span className="text-label text-fg-muted">
              Save or undo the repository settings first.
            </span>
          ) : (
            ssh &&
            !accessOk && (
              <span className="text-label text-fg-muted">
                Available after Test access passes.
              </span>
            )
          )}
        </div>
      </Section>

      <Section title="Deployment triggers">
        <div className="flex flex-col gap-2 text-body text-fg">
          <label className="flex items-center gap-2">
            <input type="radio" name="trigger" className="accent-accent" checked readOnly />
            Manual (approve each deployment)
          </label>
          <label className="flex items-center gap-2 text-fg-faint">
            <input type="radio" name="trigger" className="accent-accent" disabled />
            Deploy on push — Coming soon
          </label>
        </div>
      </Section>
    </div>
  );
}
