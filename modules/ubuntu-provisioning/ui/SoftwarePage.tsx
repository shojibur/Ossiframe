import type { ComponentInfo } from "@ossiframe/client";
import { Button, Checkbox, DataTable, ErrorState, LoadingState, Notice, PageLink, Section, Status, Toolbar, errorMessage, localTime } from "@ossiframe/ui";
import { useComponentList } from "./parts";
import {
  createPlan,
  effectiveSelection,
  installState,
  preflightSelection,
  runPreflight,
  setSelection,
  useServerEntry,
  type InstallState,
} from "./store";

export function SoftwarePage({ serverId, connected }: { serverId: string; connected: boolean }) {
  const entry = useServerEntry(serverId);
  const { list, error: listError } = useComponentList();
  if (listError) return <ErrorState title="Could not load components" message={listError} />;
  if (!list) return <LoadingState label="Loading components…" />;

  const preflight = entry.preflight;
  const selection = effectiveSelection(entry, list);
  const planCurrent = entry.plan !== null && sameSet(entry.plan.selection, selection);
  const blockers = preflight?.report.conflicts.filter((c) => c.severity === "blocker") ?? [];
  const blocked = preflight !== null && !preflight.canProvision;
  const checking = entry.busy === "preflight";
  const planning = entry.busy === "plan";
  // A plan refused because of blockers says the same as the list of blockers below.
  const err = entry.error;
  const showError = err !== null && entry.busy === null && !(blocked && err.kind === "plan" && err.reason === "blocked");

  function toggle(id: string, on: boolean) {
    const next = new Set(selection);
    if (on) next.add(id);
    else next.delete(id);
    setSelection(serverId, [...next]);
  }

  const check = (
    <Button
      variant={preflight ? "secondary" : "primary"}
      disabled={!connected || checking}
      onClick={() => void runPreflight(serverId, preflightSelection(entry, list))}
    >
      {checking ? "Checking the server…" : preflight ? "Check again" : "Check the server"}
    </Button>
  );

  return (
    <div className="flex flex-col gap-5">
      <p className="max-w-3xl text-body text-fg-muted">
        See what is installed and choose what to add. Nothing is installed or upgraded until you review a plan and approve it.
      </p>
      {!preflight ? (
        <Section title="Check the server first">
          <p className="text-body text-fg-muted">
            Ossiframe needs to read the server to show what is installed. This only reads and changes nothing.
          </p>
          <Toolbar>
            {check}
            {!connected && <span className="text-body text-fg-muted">Connect to the server first.</span>}
          </Toolbar>
          {showError && <Notice tone="error">{errorMessage(err)}</Notice>}
        </Section>
      ) : (
        <>
          <Section title="Components" aside={`Checked ${localTime(preflight.report.observedAt)}`}>
            <DataTable
              label="Components"
              rows={list}
              rowKey={(c) => c.id}
              columns={[
                {
                  key: "select",
                  header: <span className="sr-only">Select</span>,
                  // Same vertical padding as the text cells, so the box sits on the first line of the name.
                  className: "w-10 py-1.5 align-top",
                  cell: (c) => (
                    <Checkbox className="mt-0.5" aria-label={`Install ${c.title}`} checked={selection.includes(c.id)} onChange={(e) => toggle(c.id, e.target.checked)} />
                  ),
                },
                {
                  key: "component",
                  header: "Component",
                  className: "py-1.5 align-top",
                  cell: (c) => (
                    <div className="flex min-w-0 flex-col gap-0.5">
                      <span className="font-medium text-fg">
                        {c.title}
                        {c.optional && <span className="ml-2 text-label font-normal text-fg-muted">optional</span>}
                      </span>
                      <span className="text-label text-fg-muted">{c.description}</span>
                      {c.requires.length > 0 && (
                        <span className="text-label text-fg-muted">Also needs: {c.requires.join(", ")} (added automatically)</span>
                      )}
                    </div>
                  ),
                },
                {
                  key: "state",
                  header: "State",
                  className: "py-1.5 align-top",
                  cell: (c) => <StateLabel c={c} state={installState(c, preflight)} />,
                },
              ]}
            />
            <p className="text-label text-fg-muted">
              Tick only what you want to add. Installed components are left alone. Versions come from the server&apos;s package lists
              as of its last update. Upgrades are not offered yet.
            </p>
          </Section>
          {blocked && (
            <Notice tone="error">
              <p className="font-medium">This server cannot be changed yet. Fix these first, then check again:</p>
              <ul className="mt-1 list-disc space-y-1 pl-5">
                {blockers.map((b) => (
                  <li key={b.id}>{b.message}</li>
                ))}
              </ul>
            </Notice>
          )}
          {showError && <Notice tone="error">{errorMessage(err)}</Notice>}
          <Toolbar>
            <Button disabled={!connected || planning || blocked || selection.length === 0} onClick={() => void createPlan(serverId, selection)}>
              {planning ? "Creating plan…" : "Review install plan"}
            </Button>
            {check}
            {!connected && <span className="text-body text-fg-muted">Connect to the server to continue.</span>}
            {connected && !blocked && selection.length === 0 && <span className="text-body text-fg-muted">Tick a component to add it.</span>}
            {planCurrent && (
              <span className="text-body text-fg-muted">
                Plan ready. Review it on <PageLink to="ubuntu-provisioning/plan" fallback="the Plan tab">the Plan tab</PageLink>.
              </span>
            )}
          </Toolbar>
        </>
      )}
    </div>
  );
}

function StateLabel({ c, state }: { c: ComponentInfo; state: InstallState }) {
  switch (state.kind) {
    case "installed":
      return (
        <div className="flex flex-col gap-0.5">
          <Status tone="ok">Installed {state.version}</Status>
          {state.candidate && <Status tone="neutral">Update available → {state.candidate}</Status>}
        </div>
      );
    case "notInstalled":
      return <Status tone="neutral">Not installed</Status>;
    case "partial":
      return (
        <Status tone="warn">
          Partly installed ({state.installed} of {state.total} packages)
        </Status>
      );
    case "problem":
      return <Status tone="error">{c.title} package needs repair (dpkg state {state.status})</Status>;
    default:
      return <span className="text-label text-fg-muted">Not checked</span>;
  }
}

function sameSet(a: string[], b: string[]): boolean {
  return a.length === b.length && a.every((x) => b.includes(x));
}
