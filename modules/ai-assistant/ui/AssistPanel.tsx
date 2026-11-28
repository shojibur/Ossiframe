// RULE: nothing in this file contacts the AI provider except two user-triggered
// handlers: `send` (the Send/Analyze button, calls aiApi.start) and `submitQuestion`
// (the question form submit, calls aiApi.ask). Effects only read local settings
// and consent. Opening the panel never sends anything.
import { useCallback, useEffect, useState } from "react";
import { aiApi, toIpcError, type AiAnswer, type AiConsent, type AiContextInput, type AiSettings } from "@ossiframe/client";
import { Button, Notice, errorMessage } from "@ossiframe/ui";
import { AnswerView } from "./AnswerView";
import { ConsentDialog } from "./ConsentDialog";
import { PROVIDER_NAME, SettingsForm } from "./SettingsForm";

const MAX_QUESTION = 2000;

export interface AssistPanelProps {
  serverId: string;
  context: AiContextInput;
  /** Describes what will be analyzed, for example "Finding: SSH root login". */
  label: string;
  connected?: boolean;
  /** Show the question box before any answer exists (Assistant tab). */
  askFirst?: boolean;
}

export function AssistPanel({ serverId, context, label, connected = true, askFirst = false }: AssistPanelProps) {
  const [settings, setSettings] = useState<AiSettings | null>(null);
  const [consent, setConsent] = useState<AiConsent | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [showSettings, setShowSettings] = useState(false);
  const [showConsent, setShowConsent] = useState(false);
  const [answer, setAnswer] = useState<AiAnswer | null>(null);
  const [running, setRunning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [question, setQuestion] = useState("");

  // Local IPC only: reads settings and consent. No provider request.
  const reload = useCallback(async () => {
    try {
      const [s, c] = await Promise.all([aiApi.getSettings(), aiApi.getConsent(serverId)]);
      setSettings(s);
      setConsent(c);
      setLoadError(null);
    } catch (e) {
      setLoadError(errorMessage(toIpcError(e)));
    }
  }, [serverId]);

  useEffect(() => {
    // eslint-disable-next-line react-hooks/set-state-in-effect -- loads local settings on mount
    void reload();
  }, [reload]);

  const provider = settings?.provider ?? null;
  const ready = provider !== null && settings !== null && settings.hasKey[provider];
  const needsSetup = settings !== null && !ready;
  const needsConsent = ready && consent !== null && !consent.accepted;

  async function withdraw() {
    setError(null);
    try {
      await aiApi.setConsent(serverId, false, consent?.redact ?? true, false);
      setAnswer(null);
      await reload();
    } catch (e) {
      setError(errorMessage(toIpcError(e)));
    }
  }

  async function accept(redact: boolean, allowLogs: boolean) {
    setShowConsent(false);
    setError(null);
    try {
      await aiApi.setConsent(serverId, true, redact, allowLogs);
      setAnswer(null); // Changed consent clears the conversation on the backend.
      await reload(); // Saves consent only. The user still clicks Send.
    } catch (e) {
      setError(errorMessage(toIpcError(e)));
    }
  }

  // User click: sends the selected context to the provider.
  async function send() {
    if (!consent?.accepted) {
      setShowConsent(true);
      return;
    }
    setRunning(true);
    setError(null);
    try {
      setAnswer(await aiApi.start(serverId, context));
    } catch (e) {
      setError(errorMessage(toIpcError(e)));
    }
    setRunning(false);
  }

  // Form submit: sends a follow-up question to the provider.
  async function submitQuestion() {
    const q = question.trim();
    if (q === "" || q.length > MAX_QUESTION) return;
    if (!consent?.accepted) {
      setShowConsent(true);
      return;
    }
    setRunning(true);
    setError(null);
    try {
      setAnswer(await aiApi.ask(serverId, q));
      setQuestion("");
    } catch (e) {
      setError(errorMessage(toIpcError(e)));
    }
    setRunning(false);
  }

  async function cancel() {
    try {
      await aiApi.cancel(serverId);
    } catch (e) {
      setError(errorMessage(toIpcError(e)));
    }
  }

  async function clear() {
    try {
      await aiApi.clear(serverId);
      setAnswer(null);
      setError(null);
    } catch (e) {
      setError(errorMessage(toIpcError(e)));
    }
  }

  if (loadError) return <Notice tone="error">{loadError}</Notice>;
  if (!settings || !consent) return <p className="text-sm text-slate-500">Loading…</p>;

  const providerName = provider ? PROVIDER_NAME[provider] : "the provider";
  const canAsk = ready && (askFirst || answer !== null);

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="text-sm">
          <span className="text-slate-500">Analyzing: </span>
          <span className="font-medium break-words">{label}</span>
        </p>
        <Button variant="ghost" size="sm" onClick={() => setShowSettings((s) => !s)}>
          {showSettings ? "Hide AI settings" : "AI settings"}
        </Button>
      </div>

      {error && <Notice tone="error">{error}</Notice>}

      {(showSettings || needsSetup) && (
        <div className="rounded-lg border border-slate-200 p-3 dark:border-slate-800">
          {needsSetup && (
            <p className="mb-3 text-sm font-medium">Set up AI: choose a provider and add your API key.</p>
          )}
          <SettingsForm
            key={`${provider ?? "none"}:${ready}`}
            settings={settings}
            consentAccepted={consent.accepted}
            onChanged={() => void reload()}
            onWithdraw={() => void withdraw()}
            {...(showSettings ? { onDone: () => setShowSettings(false) } : {})}
          />
        </div>
      )}

      {ready && (
        <div className="flex flex-col gap-2 rounded-lg border border-slate-200 p-3 dark:border-slate-800">
          <p className="text-sm">
            This will send <span className="font-medium">{label}</span>
            {consent.accepted && consent.redact ? " (server address and hostname hidden)" : ""}, and the results of read-only
            checks {providerName} asks for, to {providerName}. Nothing is sent until you click.
          </p>
          {needsConsent && <p className="text-xs text-slate-500">You will be asked to agree to data sharing first.</p>}
          <div className="flex flex-wrap items-center gap-2">
            <Button disabled={running || !connected} onClick={() => void send()}>
              {answer ? "Analyze again" : askFirst ? "Analyze this server" : `Send to ${providerName}`}
            </Button>
            {running && (
              <Button variant="secondary" onClick={() => void cancel()}>
                Cancel
              </Button>
            )}
            {answer && !running && (
              <Button variant="ghost" onClick={() => void clear()}>
                Clear
              </Button>
            )}
            {!connected && <span className="text-sm text-slate-500">Connect to the server first.</span>}
          </div>
          {running && (
            <p className="text-sm" role="status">
              Waiting for {providerName}…
            </p>
          )}
        </div>
      )}

      {answer && <AnswerView answer={answer} />}

      {canAsk && (
        <form
          className="flex flex-col gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            void submitQuestion();
          }}
        >
          <label htmlFor={`ai-q-${serverId}`} className="text-xs font-medium text-slate-700 dark:text-slate-300">
            {answer ? "Ask a follow-up question" : "Ask a question about this server"}
          </label>
          <textarea
            id={`ai-q-${serverId}`}
            value={question}
            maxLength={MAX_QUESTION}
            rows={3}
            onChange={(e) => setQuestion(e.target.value)}
            className="w-full rounded-md border border-slate-300 bg-white p-2 text-sm text-slate-900 focus-visible:outline-2 focus-visible:outline-sky-600 dark:border-slate-700 dark:bg-slate-950 dark:text-slate-100"
          />
          <div className="flex items-center gap-2">
            <Button type="submit" disabled={running || !connected || question.trim() === ""}>
              Ask
            </Button>
            <span className="text-xs text-slate-500">
              {question.length}/{MAX_QUESTION}
            </span>
          </div>
        </form>
      )}

      {showConsent && provider && (
        <ConsentDialog
          provider={provider}
          contextLabel={label}
          onAccept={(redact, logs) => void accept(redact, logs)}
          onCancel={() => setShowConsent(false)}
        />
      )}
    </div>
  );
}
