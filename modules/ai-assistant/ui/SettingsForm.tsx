import { useState } from "react";
import { aiApi, toIpcError, type AiProvider, type AiSettings } from "@ossiframe/client";
import { Button, Field, Input, Notice, Select, Status, errorMessage } from "@ossiframe/ui";

export const PROVIDER_NAME: Record<AiProvider, string> = { anthropic: "Anthropic", openai: "OpenAI", bedrock: "Amazon Bedrock" };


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
  const [region, setRegion] = useState(settings.bedrockRegion);
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const [test, setTest] = useState<{ ok: boolean; message: string } | null>(null);
  const hasKey = settings.hasKey[provider];

  function pick(p: AiProvider) {
    setProvider(p);
    setModel(settings.models[p]);
    setKey("");
    setSaved(false);
    setTest(null);
  }

  async function save() {
    setBusy(true);
    setError(null);
    setSaved(false);
    try {
      await aiApi.setProvider(provider, model.trim(), provider === "bedrock" ? region.trim() : undefined);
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

  /** Saves what is on screen, then sends one fixed question with it. Nothing about a server is sent. */
  async function testConnection() {
    setBusy(true);
    setError(null);
    setTest(null);
    try {
      await aiApi.setProvider(provider, model.trim(), provider === "bedrock" ? region.trim() : undefined);
      if (key !== "") {
        await aiApi.setKey(provider, key);
        setKey("");
      }
      onChanged();
      setTest(await aiApi.testConnection());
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
      {test && <Notice tone={test.ok ? "info" : "error"}>{test.message}</Notice>}
      <Field label="AI provider">
        {(p) => (
          <Select {...p} value={provider} onChange={(e) => pick(e.target.value as AiProvider)}>
            <option value="anthropic">{PROVIDER_NAME.anthropic}</option>
            <option value="openai">{PROVIDER_NAME.openai}</option>
            <option value="bedrock">{PROVIDER_NAME.bedrock}</option>
          </Select>
        )}
      </Field>
      {provider === "bedrock" && (
        <Field label="AWS region" hint="Requests go to bedrock-runtime.<region>.amazonaws.com. Data leaves this computer to that region. Choosing another region asks for consent again.">
          {(p) => <Input {...p} value={region} onChange={(e) => setRegion(e.target.value)} placeholder="us-east-1" />}
        </Field>
      )}
      <Field
        label="Model id"
        hint={
          provider === "bedrock"
            ? "A Bedrock model id or inference profile id from your AWS console, for example one that starts with us. or eu. The model must support tool use and be enabled for your account."
            : "Prefilled with the current or default model."
        }
      >
        {(p) => (
          <>
            <Input {...p} list={`ai-models-${provider}`} value={model} onChange={(e) => setModel(e.target.value)} autoComplete="off" spellCheck={false} />
            <datalist id={`ai-models-${provider}`}>
              {settings.suggestedModels[provider].map((m) => (
                <option key={m} value={m} />
              ))}
            </datalist>
          </>
        )}
      </Field>
      <Field
        label={provider === "bedrock" ? "Amazon Bedrock API key" : "API key"}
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
        {hasKey && <Status tone="ok">Key saved</Status>}
        <Button type="submit" disabled={busy || model.trim() === "" || (provider === "bedrock" && region.trim() === "")}>
          Save
        </Button>
        {(hasKey || key !== "") && (
          <Button variant="secondary" disabled={busy || model.trim() === ""} onClick={() => void testConnection()}>
            Test connection
          </Button>
        )}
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
        {saved && <span className="text-label text-fg-muted">Saved.</span>}
      </div>
      {consentAccepted && (
        <div className="flex flex-col gap-1 border-t border-border pt-3">
          <p className="text-label text-fg-muted">You agreed to share data with this provider for this server.</p>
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
