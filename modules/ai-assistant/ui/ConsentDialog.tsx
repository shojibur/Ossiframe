import { useState } from "react";
import type { AiProvider } from "@ossiframe/client";
import { Button, Dialog } from "@ossiframe/ui";
import { PROVIDER_NAME } from "./SettingsForm";

/** Consent for one server and provider. Nothing is sent before Accept. */
export function ConsentDialog({
  provider,
  contextLabel,
  onAccept,
  onCancel,
}: {
  provider: AiProvider;
  contextLabel: string;
  onAccept: (redact: boolean, allowLogs: boolean) => void;
  onCancel: () => void;
}) {
  const [redact, setRedact] = useState(true);
  const [allowLogs, setAllowLogs] = useState(false);
  const name = PROVIDER_NAME[provider];
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onCancel()}
      title={`Share data with ${name}?`}
      description="Review what leaves this computer before you accept."
      footer={
        <>
          <Button variant="ghost" onClick={onCancel}>
            Cancel
          </Button>
          <Button onClick={() => onAccept(redact, allowLogs)}>Accept</Button>
        </>
      }
    >
      <div className="flex flex-col gap-3 text-sm">
        <div>
          <p className="font-medium">Data sent to {name}</p>
          <ul className="mt-1 list-disc pl-5 text-slate-700 dark:text-slate-300">
            <li>The context you choose to analyze: {contextLabel}.</li>
            <li>Results of read-only checks that the AI asks Ossiframe to run on this server.</li>
          </ul>
        </div>
        <label className="flex items-start gap-2">
          <input type="checkbox" className="mt-1" checked={redact} onChange={(e) => setRedact(e.target.checked)} />
          <span>Hide server address and hostname</span>
        </label>
        <label className="flex items-start gap-2">
          <input type="checkbox" className="mt-1" checked={allowLogs} onChange={(e) => setAllowLogs(e.target.checked)} />
          <span>
            Also allow service and NGINX logs
            <span className="block text-xs text-amber-800 dark:text-amber-300">
              Logs may contain sensitive data such as addresses, user names or request details.
            </span>
          </span>
        </label>
        <p className="text-xs text-slate-500">
          {name}&apos;s data policy applies to what is sent. Ossiframe has no AI service of its own: data goes from this
          computer straight to {name} with your API key. Secrets such as passwords, keys and .env values are not included.
          You can withdraw consent in AI settings.
        </p>
      </div>
    </Dialog>
  );
}
