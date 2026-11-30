import { useState } from "react";
import type { AiProvider } from "@ossiframe/client";
import { Button, Checkbox, Dialog } from "@ossiframe/ui";
import { PROVIDER_NAME } from "./SettingsForm";

/** Consent for one server and provider. Nothing is sent before Accept. */
export function ConsentDialog({
  provider,
  region,
  contextLabel,
  onAccept,
  onCancel,
}: {
  provider: AiProvider;
  /** The AWS region, for Bedrock. */
  region?: string;
  contextLabel: string;
  onAccept: (redact: boolean, allowLogs: boolean) => void;
  onCancel: () => void;
}) {
  const [redact, setRedact] = useState(true);
  const [allowLogs, setAllowLogs] = useState(false);
  const name = PROVIDER_NAME[provider];
  const where = provider === "bedrock" && region ? `${name} in ${region}` : name;
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onCancel()}
      title={`Share data with ${where}?`}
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
      <div className="flex flex-col gap-3 text-body">
        <div className="flex flex-col gap-1">
          <p className="font-semibold text-fg">Data sent to {where}</p>
          <ul className="list-disc pl-5 text-fg-muted">
            <li>The context you choose to analyze: {contextLabel}.</li>
            <li>Results of read-only checks that the AI asks Ossiframe to run on this server.</li>
          </ul>
        </div>
        <Checkbox checked={redact} onChange={(e) => setRedact(e.target.checked)} label="Hide server address and hostname" />
        <div className="flex flex-col gap-1.5">
          <Checkbox checked={allowLogs} onChange={(e) => setAllowLogs(e.target.checked)} label="Also allow service and NGINX logs" />
          <p className="pl-[22px] text-label text-warn">Logs may contain sensitive data such as addresses, user names or request details.</p>
        </div>
        <p className="text-label text-fg-muted">
          {name}&apos;s data policy applies to what is sent{provider === "bedrock" ? ", and your AWS account's settings apply to the model you use" : ""}. Ossiframe has no AI service of its own: data goes from this
          computer straight to {name} with your API key. Secrets such as passwords, keys and .env values are not included.
          You can withdraw consent in AI settings.
        </p>
      </div>
    </Dialog>
  );
}
