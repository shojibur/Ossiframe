// RULE: nothing in this file contacts the AI provider except two user-triggered
// handlers: `send` (the Send/Analyze button, calls aiApi.start) and `submitQuestion`
// (the Ask button, or Cmd/Ctrl+Enter in the question box as the same action, calls aiApi.ask). Effects only read local settings
// and consent. Opening the panel never sends anything.
import { useCallback, useEffect, useState } from "react";
import { aiApi, toIpcError, type AiAnswer, type AiConsent, type AiContextInput, type AiSettings } from "@ossiframe/client";
import {
  Button,
  ErrorState,
  IconButton,
  LoadingState,
  Notice,
  Shortcut,
  Status,
  Textarea,
  cn,
  errorMessage,
  icons,
} from "@ossiframe/ui";
import { AnswerView } from "./AnswerView";
import { ConsentDialog } from "./ConsentDialog";
import { PROVIDER_NAME, SettingsForm } from "./SettingsForm";

const { Settings, X } = icons;
const MAX_QUESTION = 2000;

export interface AssistPanelProps {
  serverId: string;
  context: AiContextInput;
  /** Describes what will be analyzed, for example "Finding: SSH root login". */
  label: string;
  connected?: boolean;
  /** Show the question box before any answer exists (Assistant tab). */
  askFirst?: boolean;
  /** Side panel: shows a close button in the header. */
  onClose?: () => void;
  /** Extra classes for the root, e.g. a fixed height for the inline page. */
  className?: string;
}

export function AssistPanel({ serverId, context, label, connected = true, askFirst = false, onClose, className }: AssistPanelProps) {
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

  if (loadError) {
    return (
      <div className={cn("flex min-h-0 flex-col", className)}>
        <ErrorState title="AI settings could not be read" message={loadError} onRetry={() => void reload()} />
      </div>
    );
  }
  if (!settings || !consent) {
    return (
      <div className={cn("flex min-h-0 flex-col p-4", className)}>
        <LoadingState label="Loading AI settings…" rows={3} />
      </div>
    );
  }
  const providerName = provider ? PROVIDER_NAME[provider] : "the provider";
  const canAsk = ready && (askFirst || answer !== null);
  const canSubmitQuestion = !running && connected && question.trim() !== "" && question.length <= MAX_QUESTION;
  const consentStatus = !ready ? (
    <Status tone="neutral">Not set up</Status>
  ) : consent.accepted ? (
    <Status tone="ok">Consent given</Status>
  ) : (
    <Status tone="warn">Consent needed</Status>
  );
  return (
    <div className={cn("flex min-h-0 flex-col", className)}>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1 border-b border-border px-3 py-2">
        <div className="flex min-w-0 flex-1 flex-col">
          <h2 className="text-section font-semibold text-fg">AI assistant</h2>
          <p className="truncate text-label text-fg-muted" title={label}>
            Analyzing: <span className="text-fg">{label}</span>
          </p>
        </div>
        {provider && (
          <span className="text-label text-fg-muted">
            {PROVIDER_NAME[provider]}
            {provider === "bedrock" && settings ? ` (${settings.bedrockRegion})` : ""}
          </span>
        )}
        {consentStatus}
        <IconButton
          label={showSettings ? "Hide AI settings" : "AI settings"}
          icon={<Settings size={14} />}
          aria-pressed={showSettings}
          onClick={() => setShowSettings((s) => !s)}
        />
        {onClose && <IconButton label="Close assistant" icon={<X size={14} />} onClick={onClose} />}
      </div>

      <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-3 py-3">
        {error && <Notice tone="error">{error}</Notice>}
        {(showSettings || needsSetup) && (
          <div className="flex flex-col gap-2 border-b border-border pb-3">
            {needsSetup && <p className="text-body font-medium text-fg">Set up AI: choose a provider and add your API key.</p>}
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
        {running && (
          <p className="text-body text-fg-muted" role="status">
            Waiting for {providerName}…
          </p>
        )}
        {answer && <AnswerView answer={answer} />}
        {!answer && !running && ready && <p className="text-body text-fg-muted">No answer yet. Nothing is sent until you click.</p>}
      </div>

      {ready && (
        <div
          className="flex flex-col gap-2 border-t border-border px-3 py-2"
          onKeyDown={(e) => {
            // Keyboard equivalent of clicking Ask. Only from the question box; buttons keep their own Enter.
            if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && e.target instanceof HTMLTextAreaElement) {
              e.preventDefault();
              if (canSubmitQuestion) void submitQuestion();
            }
          }}
        >
          <p className="text-label text-fg-muted">
            This will send <span className="font-medium text-fg">{label}</span>
            {consent.accepted && consent.redact ? " (server address and hostname hidden)" : ""}, and the results of read-only
            checks {providerName} asks for, to {providerName}. Nothing is sent until you click.
            {needsConsent && " You will be asked to agree to data sharing first."}
          </p>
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
            {!connected && <span className="text-label text-fg-muted">Connect to the server first.</span>}
          </div>
          {canAsk && (
            <form
              className="flex flex-col gap-1.5"
              onSubmit={(e) => {
                e.preventDefault();
                void submitQuestion();
              }}
            >
              <label htmlFor={`ai-q-${serverId}`} className="text-label font-medium text-fg-muted">
                {answer ? "Ask a follow-up question" : "Ask a question about this server"}
              </label>
              <Textarea
                id={`ai-q-${serverId}`}
                value={question}
                maxLength={MAX_QUESTION}
                rows={3}
                onChange={(e) => setQuestion(e.target.value)}
              />
              <div className="flex items-center gap-2">
                <Button type="submit" variant="secondary" disabled={running || !connected || question.trim() === ""}>
                  Ask
                </Button>
                <span className="inline-flex items-center gap-1 text-label text-fg-muted">
                  <Shortcut keys="Enter" /> to ask
                </span>
                <span className="ml-auto text-label text-fg-muted tabular-nums">
                  {question.length}/{MAX_QUESTION}
                </span>
              </div>
            </form>
          )}
        </div>
      )}
      {showConsent && provider && (
        <ConsentDialog
          provider={provider}
          region={settings?.bedrockRegion}
          contextLabel={label}
          onAccept={(redact, logs) => void accept(redact, logs)}
          onCancel={() => setShowConsent(false)}
        />
      )}
    </div>
  );
}
