import { AssistPanel } from "./AssistPanel";

/** The Assistant tab: the same panel inline, with a whole-server context. */
export function AssistantPage({ serverId, connected }: { serverId: string; connected: boolean }) {
  return (
    <div className="flex max-w-3xl flex-col gap-3">
      <p className="text-xs text-slate-500">
        Optional. Uses your own API key and sends data to the provider you choose only when you click Analyze or Ask.
      </p>
      <AssistPanel serverId={serverId} context={{ kind: "server" }} label="This server" connected={connected} askFirst />
    </div>
  );
}
