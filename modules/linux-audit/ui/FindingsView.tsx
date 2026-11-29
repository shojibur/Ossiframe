// Findings list with filters, search and a detail panel. Used by Diagnostics (all categories)
// and Security (a category preset). All strings from the server or the audit are rendered as
// text; nothing here uses HTML injection.
import { useMemo, useState } from "react";
import {
  AssistButton,
  Badge,
  Code,
  DataTable,
  DisconnectedState,
  EmptyState,
  Input,
  KeyValue,
  Mono,
  Notice,
  PageLink,
  Select,
  SeverityBadge,
  Status,
  Toolbar,
  localTime,
  type Tone,
} from "@ossiframe/ui";
import type { Category, CheckResult, Outcome, Severity } from "./audit-types";
import {
  auditStepsOf,
  incompleteLabel,
  type ScanEntry,
  useScanEntry,
  useServerEndpoint,
} from "./scan-store";

interface Row {
  key: string;
  step: string;
  check: CheckResult;
}

const OVERVIEW_PAGE = "linux-inventory";
const CATEGORIES: Category[] = ["resources", "services", "network", "security", "updates"];
const SEVERITIES: Severity[] = ["critical", "high", "medium", "low", "info"];
const SEVERITY_RANK: Record<Severity, number> = { critical: 0, high: 1, medium: 2, low: 3, info: 4 };
const OUTCOMES: { id: Outcome; label: string }[] = [
  { id: "finding", label: "Finding" },
  { id: "passed", label: "Passed" },
  { id: "unavailable", label: "Unavailable" },
  { id: "incomplete", label: "Incomplete" },
  { id: "error", label: "Error" },
  { id: "notApplicable", label: "Not applicable" },
];
const OUTCOME_LABEL = Object.fromEntries(OUTCOMES.map((o) => [o.id, o.label])) as Record<Outcome, string>;
const OUTCOME_TONE: Record<Outcome, Tone> = {
  passed: "ok",
  finding: "warn",
  unavailable: "neutral",
  incomplete: "neutral",
  notApplicable: "neutral",
  error: "error",
};
const OUTCOME_ORDER: Record<Outcome, number> = {
  finding: 0,
  error: 1,
  incomplete: 2,
  unavailable: 3,
  passed: 4,
  notApplicable: 5,
};

function rowsOf(entry: ScanEntry, categories: Category[] | undefined): Row[] {
  const rows: Row[] = [];
  for (const step of entry.steps) {
    (entry.results[step]?.checks ?? []).forEach((check, i) => {
      if (categories && !categories.includes(check.category)) return;
      rows.push({ key: `${step}/${check.ruleId}/${check.resource ?? ""}/${i}`, step, check });
    });
  }
  return rows.sort((a, b) => {
    const o = OUTCOME_ORDER[a.check.outcome] - OUTCOME_ORDER[b.check.outcome];
    if (o !== 0) return o;
    return SEVERITY_RANK[a.check.severity ?? "info"] - SEVERITY_RANK[b.check.severity ?? "info"];
  });
}

function cap(s: string): string {
  return s.charAt(0).toUpperCase() + s.slice(1);
}

function matches(row: Row, q: string): boolean {
  if (!q) return true;
  const c = row.check;
  return [c.title, c.ruleId, c.resource ?? "", c.explanation, c.category].some((s) => s.toLowerCase().includes(q));
}

/** Findings and checks that could not be assessed. */
const EXPLAINABLE = new Set<Outcome>(["finding", "unavailable", "incomplete", "error"]);

function Count({ label, value }: { label: string; value: number }) {
  return (
    <span className="inline-flex items-center gap-1.5 text-label text-fg-muted">
      {label} <span className="font-semibold text-fg tabular-nums">{value}</span>
    </span>
  );
}

function Heading({ children }: { children: string }) {
  return <h4 className="text-label font-semibold text-fg-muted">{children}</h4>;
}

function Detail({ row, stale, serverId }: { row: Row; stale: boolean; serverId: string }) {
  const c = row.check;
  return (
    <div className="flex flex-col gap-3 rounded-md border border-border p-3" aria-label="Finding details" role="region">
      <div className="flex flex-wrap items-center gap-2">
        <h3 className="text-section font-semibold text-fg">{c.title}</h3>
        {c.severity && <SeverityBadge severity={c.severity} />}
        <Status tone={OUTCOME_TONE[c.outcome]}>{OUTCOME_LABEL[c.outcome]}</Status>
        {c.inferred && (
          <span title="This conclusion goes beyond what was directly observed.">
            <Badge tone="info">Inferred</Badge>
          </span>
        )}
        {EXPLAINABLE.has(c.outcome) && (
          <AssistButton serverId={serverId} context={{ kind: "finding", check: c }} label={`Finding: ${c.title}`}>
            Explain finding
          </AssistButton>
        )}
      </div>
      <KeyValue
        rows={[
          ["Rule", <Mono key="r">{c.ruleId}</Mono>],
          ["Category", c.category],
          ["Resource", c.resource ? <Mono key="s">{c.resource}</Mono> : "none"],
          ["Observed", `${localTime(c.observedAt)}${stale ? " (server not connected now)" : ""}`],
        ]}
      />
      <section className="flex flex-col gap-1">
        <Heading>Explanation</Heading>
        <p className="text-body break-words whitespace-pre-wrap text-fg">{c.explanation}</p>
      </section>
      {c.recommendation && (
        <section className="flex flex-col gap-1">
          <Heading>Recommendation</Heading>
          <p className="text-body break-words whitespace-pre-wrap text-fg">{c.recommendation}</p>
          <p className="text-label text-fg-muted">Advice only. Doctor does not change the server.</p>
        </section>
      )}
      <section className="flex flex-col gap-1">
        <Heading>Evidence</Heading>
        {c.evidence.length === 0 ? (
          <p className="text-body text-fg-muted">No evidence lines.</p>
        ) : (
          <Code maxHeight={192}>{c.evidence.join("\n")}</Code>
        )}
      </section>
      {c.limitations.length > 0 && (
        <section className="flex flex-col gap-1">
          <Heading>Limitations</Heading>
          <ul className="list-disc pl-5 text-body break-words text-fg">
            {c.limitations.map((l, i) => (
              <li key={i}>{l}</li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}

export interface FindingsViewProps {
  serverId: string;
  connected: boolean;
  /** Show only checks of these categories. All when omitted. */
  categories?: Category[];
  /** Noun for empty-state text, for example "diagnostic" or "security". */
  noun: string;
}

export function FindingsView({ serverId, connected, categories, noun }: FindingsViewProps) {
  const endpoint = useServerEndpoint(serverId, connected);
  // While the endpoint is unknown, "" never matches a stored endpoint, so nothing shows.
  const entry = useScanEntry(serverId, endpoint ?? "");
  const [severity, setSeverity] = useState<"all" | Severity>("all");
  const [outcome, setOutcome] = useState<"all" | Outcome>("all");
  const [category, setCategory] = useState<"all" | Category>("all");
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState<string | null>(null);

  const all = useMemo(() => rowsOf(entry, categories), [entry, categories]);
  const q = query.trim().toLowerCase();
  const visible = useMemo(
    () =>
      all.filter(
        (r) =>
          (outcome === "all" || r.check.outcome === outcome) &&
          (severity === "all" || (r.check.outcome === "finding" && r.check.severity === severity)) &&
          (category === "all" || r.check.category === category) &&
          matches(r, q),
      ),
    [all, outcome, severity, category, q],
  );
  const counts = useMemo(() => {
    const o: Record<Outcome, number> = { passed: 0, finding: 0, unavailable: 0, incomplete: 0, notApplicable: 0, error: 0 };
    const s: Record<Severity, number> = { critical: 0, high: 0, medium: 0, low: 0, info: 0 };
    for (const r of all) {
      o[r.check.outcome] += 1;
      if (r.check.outcome === "finding" && r.check.severity) s[r.check.severity] += 1;
    }
    return { o, s };
  }, [all]);

  const detail = visible.find((r) => r.key === selected) ?? null;
  const incomplete = incompleteLabel(entry);
  const errorSteps = Object.entries(entry.stepErrors);
  const hasScan = entry.scanId > 0;
  const filtered = outcome !== "all" || severity !== "all" || category !== "all" || q !== "";
  const categoryOptions = categories ?? CATEGORIES;
  const overviewLink = (
    <PageLink to={OVERVIEW_PAGE} fallback="the Overview page">
      Overview
    </PageLink>
  );

  if (!hasScan) {
    return connected ? (
      <EmptyState
        title="No assessment has run for this server yet"
        description={<>Start a scan from the {overviewLink} page to see {noun} results.</>}
      />
    ) : (
      <DisconnectedState
        message={<>No assessment results for this server. Connect and run a scan from the {overviewLink} page.</>}
      />
    );
  }

  return (
    <div className="flex flex-col gap-3">
      {entry.stale && (
        <Notice tone="warn">
          These results may be out of date. The server is not connected now
          {entry.staleAt ? `; the connection was lost at ${localTime(entry.staleAt)}` : ""}. They were collected
          {entry.finishedAt ? ` at ${localTime(entry.finishedAt)}` : " earlier"}.
        </Notice>
      )}
      {incomplete && <Notice tone="warn">{incomplete}. Results below cover only the steps that ran.</Notice>}
      {errorSteps.map(([step, message]) => (
        <Notice key={step} tone="error">
          Step {step} failed: {message}
        </Notice>
      ))}
      {entry.state === "running" && (
        <Status tone="busy">
          Scan running{entry.current ? `: ${entry.current}` : ""}. Results appear as steps finish.
        </Status>
      )}
      <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
        {SEVERITIES.map((s) => (
          <Count key={s} label={cap(s)} value={counts.s[s]} />
        ))}
        <Count label="Passed" value={counts.o.passed} />
        <Count label="Not assessed" value={counts.o.unavailable + counts.o.incomplete + counts.o.error} />
        <Count label="Not applicable" value={counts.o.notApplicable} />
      </div>
      <Toolbar aria-label="Filters">
        <div className="w-64">
          <Input
            type="search"
            aria-label="Search checks"
            placeholder="Search title, rule, resource"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        </div>
        <div className="w-40">
          <Select aria-label="Filter by outcome" value={outcome} onChange={(e) => setOutcome(e.target.value as "all" | Outcome)}>
            <option value="all">All outcomes</option>
            {OUTCOMES.map((o) => (
              <option key={o.id} value={o.id}>
                {o.label}
              </option>
            ))}
          </Select>
        </div>
        <div className="w-36">
          <Select aria-label="Filter by severity" value={severity} onChange={(e) => setSeverity(e.target.value as "all" | Severity)}>
            <option value="all">All severities</option>
            {SEVERITIES.map((s) => (
              <option key={s} value={s}>
                {cap(s)}
              </option>
            ))}
          </Select>
        </div>
        <div className="w-36">
          <Select aria-label="Filter by category" value={category} onChange={(e) => setCategory(e.target.value as "all" | Category)}>
            <option value="all">All categories</option>
            {categoryOptions.map((c) => (
              <option key={c} value={c}>
                {cap(c)}
              </option>
            ))}
          </Select>
        </div>
        <span className="text-label text-fg-muted tabular-nums">
          {visible.length} of {all.length}
        </span>
        <div className="ml-auto">
          {entry.state !== "running" && (
            <AssistButton
              serverId={serverId}
              context={{ kind: "auditReport", steps: auditStepsOf(entry) }}
              label="Assessment results"
            >
              Analyze with AI
            </AssistButton>
          )}
        </div>
      </Toolbar>
      {all.length === 0 ? (
        <EmptyState
          title={entry.state === "running" ? `No ${noun} results yet` : `This scan produced no ${noun} results`}
          description={
            entry.state === "running" ? undefined : "That does not mean the server is free of issues."
          }
        />
      ) : (
        <div className="grid items-start gap-4 lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
          <DataTable
            label="Checks"
            rows={visible}
            rowKey={(r) => r.key}
            empty={filtered ? "No checks match the current filters." : "Nothing to show."}
            onRowClick={(r) => setSelected(r.key === selected ? null : r.key)}
            selectedKey={selected}
            columns={[
              {
                key: "sev",
                header: "Severity",
                className: "w-28",
                // Only findings have a severity; the Outcome column covers the other rows.
                cell: (r) => (r.check.severity ? <SeverityBadge severity={r.check.severity} /> : null),
              },
              {
                key: "outcome",
                header: "Outcome",
                className: "w-32",
                cell: (r) => <Status tone={OUTCOME_TONE[r.check.outcome]}>{OUTCOME_LABEL[r.check.outcome]}</Status>,
              },
              {
                key: "title",
                header: "Finding",
                className: "py-1 break-words",
                cell: (r) => (
                  <span className={r.key === selected ? "font-semibold" : undefined}>
                    {r.check.title}
                    {r.check.inferred && <span className="ml-2 text-label text-fg-muted">Inferred</span>}
                  </span>
                ),
              },
              {
                key: "res",
                header: "Resource",
                cell: (r) => (r.check.resource ? <Mono className="break-words">{r.check.resource}</Mono> : <span className="text-fg-faint">n/a</span>),
              },
              { key: "cat", header: "Category", className: "w-24 capitalize text-fg-muted", cell: (r) => r.check.category },
            ]}
          />
          {detail ? (
            <Detail row={detail} stale={entry.stale} serverId={serverId} />
          ) : (
            <p className="text-body text-fg-muted">Select a check to see its evidence and explanation.</p>
          )}
        </div>
      )}
    </div>
  );
}
