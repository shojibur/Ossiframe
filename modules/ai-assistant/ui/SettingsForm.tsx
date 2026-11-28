import { useState } from "react";
import { aiApi, toIpcError, type AiProvider, type AiSettings } from "@ossiframe/client";
import { Button, Field, Input, Notice, errorMessage } from "@ossiframe/ui";

export const PROVIDER_NAME: Record<AiProvider, string> = { anthropic: "Anthropic", openai: "OpenAI" };

const selectClass =
  "h-9 w-full rounded-md border border-slate-300 bg-white px-2 text-sm text-slate-900 focus-visible:outline-2 focus-visible:outline-sky-600 dark:border-slate-700 dark:bg-slate-950 dark:text-slate-100";

/**
 * Provider, model and API key. The key field is write-only: it is sent to the OS
 * keychain and never shown again. Only a "saved" indicator comes back.
 */
export function SettingsForm({
  settings,
  consentAccepted,
  onChanged,
  onWithdraw,
  onDone,
}: {
  settings: AiSettings;
  consentAccepted: boolean;
  /** Settings were saved or a key was added or removed. Reload settings. */
  onChanged: () => void;
  onWithdraw: () => void;
  onDone?: () => void;
}) {
  const [provider, setProvider] = useState<AiProvider>(settings.provider ?? "anthropic");
  const [model, setModel] = useState(settings.models[settings.provider ?? "anthropic"]);
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const hasKey = settings.hasKey[provider];

  function pick(p: AiProvider) {
    setProvider(p);
    setModel(settings.models[p]);
    setKey("");
    setSaved(false);
  }

  async function save() {
    setBusy(true);
    setError(null);
    setSaved(false);
    try {
      await aiApi.setProvider(provider, model.trim());
      if (key !== "") {
        await aiApi.setKey(provider, key);
        setKey("");
      }
      setSaved(true);
      onChanged();
    } catch (e) {
      setError(errorMessage(toIpcError(e)));
    }
    setBusy(false);
  }

  async function removeKey() {
    setBusy(true);
    setError(null);
    try {
      await aiApi.deleteKey(provider);
      onChanged();
    } catch (e) {
      setError(errorMessage(toIpcError(e)));
    }
    setBusy(false);
  }

  return (
    <form
      className="flex flex-col gap-3"
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      {error && <Notice tone="error">{error}</Notice>}
      <Field label="AI provider">
        {(p) => (
          <select {...p} className={selectClass} value={provider} onChange={(e) => pick(e.target.value as AiProvider)}>
            <option value="anthropic">{PROVIDER_NAME.anthropic}</option>
            <option value="openai">{PROVIDER_NAME.openai}</option>
          </select>
        )}
      </Field>
      <Field label="Model id" hint="Prefilled with the current or default model.">
        {(p) => <Input {...p} value={model} onChange={(e) => setModel(e.target.value)} autoComplete="off" spellCheck={false} />}
      </Field>
      <Field
        label="API key"
        hint={
          hasKey
            ? "A key is saved in the OS keychain. Enter a new one only to replace it. It is never shown."
            : "Stored in the OS keychain. It is never shown again after saving."
        }
      >
        {(p) => (
          <Input
            {...p}
            type="password"
            value={key}
            onChange={(e) => setKey(e.target.value)}
            autoComplete="off"
            spellCheck={false}
            placeholder={hasKey ? "Key saved" : ""}
          />
        )}
      </Field>
      <div className="flex flex-wrap items-center gap-2">
        {hasKey && <span className="text-xs font-medium text-emerald-700 dark:text-emerald-400">Key saved</span>}
        <Button type="submit" disabled={busy || model.trim() === ""}>
          Save
        </Button>
        {hasKey && (
          <Button variant="secondary" disabled={busy} onClick={() => void removeKey()}>
            Remove key
          </Button>
        )}
        {onDone && (
          <Button variant="ghost" onClick={onDone}>
            Close
          </Button>
        )}
        {saved && <span className="text-xs text-slate-500">Saved.</span>}
      </div>
      {consentAccepted && (
        <div className="flex flex-col gap-1 border-t border-slate-200 pt-3 dark:border-slate-800">
          <p className="text-xs text-slate-500">You agreed to share data with this provider for this server.</p>
          <div>
            <Button variant="secondary" size="sm" onClick={onWithdraw}>
              Withdraw consent
            </Button>
          </div>
        </div>
      )}
    </form>
  );
}
