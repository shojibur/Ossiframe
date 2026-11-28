import { AssistPanel } from "./AssistPanel";

/** The Assistant tab: the same panel layout inline, with a whole-server context. */
export function AssistantPage({ serverId, connected }: { serverId: string; connected: boolean }) {
  return (
    <div className="flex max-w-3xl flex-col gap-3">
      <p className="text-label text-fg-muted">
        Optional. Uses your own API key and sends data to the provider you choose only when you click Analyze or Ask.
      </p>
      <AssistPanel
        serverId={serverId}
        context={{ kind: "server" }}
        label="This server"
        connected={connected}
        askFirst
        className="h-[min(720px,calc(100vh-14rem))] min-h-[420px] rounded-md border border-border"
      />
    </div>
  );
}
