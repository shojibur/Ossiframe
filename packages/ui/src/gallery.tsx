// Development-only component gallery. Apps load it with a dynamic import() behind
// `import.meta.env.DEV && location.hash === "#gallery"`, so production builds never include it.
// Everything shown here is sample data, not read from any server.
import { Boxes, Download, Settings } from "lucide-react";
import { useState, type ReactNode } from "react";
import { Badge, Kbd, Shortcut } from "./badge";
import { Button, IconButton } from "./button";
import { ConfirmDialog, Dialog } from "./dialog";
import { DataTable } from "./data-table";
import { Checkbox, Field, Input, Select, Textarea } from "./field";
import { Code, Metric, PageHeader, Section, Skeleton, Toolbar } from "./layout";
import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "./menu";
import { MetricChart } from "./metric-chart";
import { ResizeHandle, useResizable } from "./resizable";
import { SeverityBadge, type SeverityLevel } from "./severity-badge";
import { DisconnectedState, EmptyState, ErrorState, LoadingState, UnavailableState } from "./states";
import { KeyValue, Mono, Notice, Status, StatusBadge } from "./status";
import { Tabs } from "./tabs";
import { ApprovalLayout, OperationHeader, StepList, StepOutput, VerificationTable, stepTone, type StepStatus } from "./operation";
import { PageLink } from "./workspace-nav";
import { useTheme, type ThemePreference } from "./theme";

const rows = [
  { name: "web-01", host: "203.0.113.10", cpu: "12%", state: "ok" as const },
  { name: "db-01", host: "203.0.113.11", cpu: "63%", state: "warn" as const },
  { name: "cache-01", host: "203.0.113.12", cpu: "0%", state: "error" as const },
];

const severities: SeverityLevel[] = ["critical", "high", "medium", "low", "info"];

function Block({ title, children }: { title: string; children: ReactNode }) {
  return (
    <Section title={title}>
      <div className="flex flex-col gap-3">{children}</div>
    </Section>
  );
}

function Showcase() {
  const [tab, setTab] = useState("software");
  const [dialog, setDialog] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const [approval, setApproval] = useState(false);
  const [step, setStep] = useState("2");
  const sampleSteps: { id: string; title: string; status: StepStatus; exitCode?: number; duration?: string }[] = [
    { id: "1", title: "Update package index", status: "succeeded", exitCode: 0, duration: "4.1 s" },
    { id: "2", title: "Install nginx", status: "failed", exitCode: 100, duration: "9.8 s" },
    { id: "3", title: "Enable service", status: "skipped" },
    { id: "4", title: "Reload firewall", status: "pending" },
    { id: "5", title: "Check ports", status: "running" },
    { id: "6", title: "Write config", status: "cancelled" },
    { id: "7", title: "Restart", status: "unknown" },
  ];
  const panel = useResizable({ storageKey: "ossiframe.gallery.panel", min: 120, max: 320, default: 200, side: "right" });
  return (
    <div className="flex flex-col gap-6 p-5">
      <p className="rounded-md border border-warn/60 px-3 py-2 text-label text-fg">Sample data. Nothing on this page comes from a server.</p>

      <Block title="Buttons">
        <Toolbar>
          <Button>Primary</Button>
          <Button variant="secondary">Secondary</Button>
          <Button variant="ghost">Ghost</Button>
          <Button variant="danger">Danger</Button>
          <Button disabled>Disabled</Button>
          <Button size="sm">Small</Button>
          <Button variant="secondary" size="sm">
            <Download size={13} aria-hidden /> With icon
          </Button>
          <IconButton label="Settings" icon={<Settings size={15} />} />
          <Button variant="default">Alias default</Button>
          <Button variant="destructive">Alias destructive</Button>
        </Toolbar>
      </Block>

      <Block title="Form controls">
        <div className="grid max-w-xl grid-cols-2 gap-3">
          <Field label="Name" hint="A hint under the field.">
            {(p) => <Input {...p} placeholder="web-01" />}
          </Field>
          <Field label="With error" error="This value is not valid.">
            {(p) => <Input {...p} defaultValue="bad value" />}
          </Field>
          <Field label="Select">
            {(p) => (
              <Select {...p}>
                <option>Ubuntu 24.04</option>
                <option>Ubuntu 26.04</option>
              </Select>
            )}
          </Field>
          <Field label="Textarea">{(p) => <Textarea {...p} placeholder="Notes" />}</Field>
          <Checkbox label="Save to the OS keychain" />
          <Checkbox label="Disabled" disabled />
        </div>
      </Block>

      <Block title="Status, badges, keys">
        <Toolbar>
          <Status tone="ok">Connected</Status>
          <Status tone="warn">Degraded</Status>
          <Status tone="error">Failed</Status>
          <Status tone="info">Info</Status>
          <Status tone="neutral">Disconnected</Status>
          <Status tone="busy">Connecting</Status>
          <StatusBadge tone="ok">StatusBadge</StatusBadge>
        </Toolbar>
        <Toolbar>
          <Badge>Neutral</Badge>
          <Badge tone="accent">Accent</Badge>
          <Badge tone="ok">OK</Badge>
          <Badge tone="warn">Warn</Badge>
          <Badge tone="danger">Danger</Badge>
          <Badge tone="info">Info</Badge>
          {severities.map((s) => (
            <SeverityBadge key={s} severity={s} />
          ))}
        </Toolbar>
        <Toolbar>
          <Kbd>Esc</Kbd>
          <Shortcut keys="K" />
          <Mono>ssh-ed25519 SHA256:abc123</Mono>
        </Toolbar>
      </Block>

      <Block title="Notices">
        <Notice tone="error">Sample error message.</Notice>
        <Notice tone="warn">Sample warning message.</Notice>
        <Notice tone="info">Sample information message.</Notice>
      </Block>

      <Block title="Page header and tabs">
        <div className="rounded-md border border-border">
          <PageHeader
            title="web-01"
            description={<span className="font-mono text-label">deploy@203.0.113.10:22</span>}
            status={<Status tone="ok">Connected</Status>}
            actions={<Button variant="secondary">Disconnect</Button>}
            tabs={
              <Tabs
                label="Sample tabs"
                value={tab}
                onChange={setTab}
                tabs={[
                  { id: "software", label: "Software" },
                  { id: "preflight", label: "Preflight" },
                  { id: "plan", label: "Plan" },
                ]}
              />
            }
          />
        </div>
      </Block>

      <Block title="Metrics, key-values, chart">
        <div className="flex gap-10">
          <Metric label="CPU" value="12%" sub="4 cores" />
          <Metric label="Memory" value="3.4 GiB" sub="of 8 GiB" />
          <Metric label="Apps" value="7" />
        </div>
        <KeyValue rows={[["Hostname", "web-01"], ["OS", "Ubuntu 24.04 LTS"], ["Kernel", <Mono key="k">6.8.0-31-generic</Mono>]]} />
        <MetricChart title="CPU (sample)" series={[{ label: "cpu", points: [10, 14, null, 40, 33, 20, 12] }, { label: "load", points: [5, 8, 9, 30, 28, 18, 9] }]} format={(v) => `${Math.round(v)}%`} max={100} />
      </Block>

      <Block title="Data table">
        <DataTable
          label="Sample servers"
          columns={[
            { key: "name", header: "Name", cell: (r) => r.name },
            { key: "host", header: "Host", cell: (r) => <Mono>{r.host}</Mono> },
            { key: "state", header: "State", cell: (r) => <Status tone={r.state}>{r.state === "ok" ? "Healthy" : r.state === "warn" ? "Degraded" : "Down"}</Status> },
            { key: "cpu", header: "CPU", align: "right", cell: (r) => r.cpu },
          ]}
          rows={rows}
          rowKey={(r) => r.name}
          onRowClick={() => undefined}
        />
        <DataTable label="Empty sample" columns={[{ key: "a", header: "Name", cell: () => null }]} rows={[]} rowKey={() => "x"} empty="Nothing to show." />
      </Block>

      <Block title="Code and skeleton">
        <Code>{"$ systemctl status nginx\n● nginx.service - A high performance web server\n   Active: active (running)"}</Code>
        <div className="flex max-w-xs flex-col gap-2">
          <Skeleton className="w-full" />
          <Skeleton className="w-3/5" />
        </div>
      </Block>

      <Block title="Menu, dialogs, resize handle">
        <Toolbar>
          <Menu>
            <MenuTrigger asChild>
              <Button variant="secondary">Menu</Button>
            </MenuTrigger>
            <MenuContent>
              <MenuItem shortcut={<Shortcut keys="K" />}>Go to…</MenuItem>
              <MenuSeparator />
              <MenuItem>Edit</MenuItem>
            </MenuContent>
          </Menu>
          <Button variant="secondary" onClick={() => setDialog(true)}>
            Dialog
          </Button>
          <Button variant="secondary" onClick={() => setConfirm(true)}>
            ConfirmDialog
          </Button>
        </Toolbar>
        <Dialog open={dialog} onOpenChange={setDialog} title="Sample dialog" description="Dialog description." footer={<Button onClick={() => setDialog(false)}>Close</Button>}>
          <p className="text-body">Dialog content.</p>
        </Dialog>
        <ConfirmDialog open={confirm} onOpenChange={setConfirm} title="Remove sample?" description="Sample confirmation." confirmLabel="Remove" destructive onConfirm={() => setConfirm(false)} />
        <div className="flex h-20 rounded-md border border-border">
          <div style={{ width: panel.width }} className="relative flex shrink-0 items-center justify-center border-r border-border text-label text-fg-muted">
            {panel.width}px
            <ResizeHandle resizable={panel} label="Resize sample panel" />
          </div>
          <div className="flex flex-1 items-center justify-center text-label text-fg-muted">Drag the edge, or focus it and use arrow keys, Home and End.</div>
        </div>
      </Block>

      <Block title="Operation layout (sample data)">
        <OperationHeader title="Install software" state="Failed" stateTone={stepTone("failed")} created="10:00:01" started="10:00:03" finished="10:00:20" duration="17 s" actions={<Button variant="secondary">Roll back</Button>} />
        <StepList steps={sampleSteps} selectedId={step} onSelect={setStep} />
        <StepOutput title={`Step ${step} output`} output={"E: Unable to locate package sample"} note="Logs are bounded. Only the last part of the output is kept." />
        <VerificationTable
          rows={[
            { component: "nginx", check: "Service is active", essential: true, status: "passed", detail: "active (running)" },
            { component: "nginx", check: "Port 80 listens", essential: true, status: "failed", detail: "not listening" },
            { component: "ufw", check: "Rule present", essential: false, status: "unknown" },
          ]}
        />
        <p className="text-body">
          <PageLink to="sample/missing" fallback="Plain text when the page is unavailable">Link to a page</PageLink> (outside a workspace, so the fallback shows).
        </p>
      </Block>
      <Block title="Approval layout (sample data)">
        <Button variant="secondary" onClick={() => setApproval(true)}>Open approval</Button>
        <ApprovalLayout
          open={approval}
          onOpenChange={setApproval}
          title="Approve plan (sample data)"
          description="Review what will change."
          sections={[
            { title: "Target", children: <p>deploy@203.0.113.10:22, host key <Mono>SHA256:abc123</Mono></p> },
            { title: "Changes", children: <ul className="list-disc pl-5"><li>Install nginx</li><li>Open port 80</li></ul> },
            { title: "Privileges", children: <p>Runs commands with sudo.</p> },
          ]}
          technicalDetails={<Mono>plan-id 0000 digest 0000</Mono>}
          approveLabel="Approve and run"
          onApprove={() => setApproval(false)}
        />
      </Block>
      <Block title="States">
        <div className="grid grid-cols-2 gap-4">
          <div className="rounded-md border border-border"><LoadingState label="Loading servers…" /></div>
          <div className="rounded-md border border-border"><EmptyState title="No applications yet" description="Create one to deploy." action={<Button><Boxes size={14} aria-hidden /> Create application</Button>} /></div>
          <div className="rounded-md border border-border"><ErrorState message="Command failed." exitCode={1} stderr={"E: Unable to locate package sample"} onRetry={() => undefined} /></div>
          <div className="rounded-md border border-border"><DisconnectedState endpoint="deploy@203.0.113.10:22" hostKey="ssh-ed25519 SHA256:abc123" onConnect={() => undefined} /></div>
          <div className="rounded-md border border-border"><UnavailableState reason="This needs sudo access, which is not available for this user." /></div>
        </div>
      </Block>
    </div>
  );
}

/** Every shared component, in the light and dark theme side by side. */
export function ComponentGallery() {
  const theme = useTheme();
  return (
    <div className="h-full overflow-y-auto bg-surface text-fg">
      <header className="flex items-center justify-between border-b border-border px-5 py-3">
        <h1 className="text-title font-semibold">Component gallery (development only)</h1>
        <label className="flex shrink-0 items-center gap-2 whitespace-nowrap text-label text-fg-muted">
          App theme
          <Select value={theme.preference} onChange={(e) => theme.setPreference(e.target.value as ThemePreference)} className="w-28">
            <option value="system">System</option>
            <option value="light">Light</option>
            <option value="dark">Dark</option>
          </Select>
        </label>
      </header>
      <div className="grid grid-cols-2">
        <div data-theme="light" className="min-w-0 bg-surface text-fg">
          <Showcase />
        </div>
        <div data-theme="dark" className="min-w-0 border-l border-border bg-surface text-fg">
          <Showcase />
        </div>
      </div>
    </div>
  );
}
