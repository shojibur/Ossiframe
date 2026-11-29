import { useState } from "react";
import { api, toIpcError } from "@ossiframe/client";
import { Button, DisconnectedState, KeyValue, Notice, errorMessage, localTime } from "@ossiframe/ui";
/** Result of the `{{module_id}}` / `uptime` operation. */
interface Uptime {
  observedAt: string;
  uptime: string;
}
export function {{type_name}}Page({ serverId, connected }: { serverId: string; connected: boolean }) {
  const [result, setResult] = useState<Uptime | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  async function load() {
    setLoading(true);
    setError(null);
    try {
      setResult(await api.runOperation<Uptime>(serverId, "{{module_id}}", "uptime", null));
    } catch (e) {
      setError(errorMessage(toIpcError(e)));
    } finally {
      setLoading(false);
    }
  }
  if (!connected) return <DisconnectedState message="Connect to the server to read its uptime." />;
  return (
    <div className="flex flex-col gap-4">
      <div>
        <Button onClick={() => void load()} disabled={loading}>
          {loading ? "Reading…" : "Read uptime"}
        </Button>
      </div>
      {error && <Notice tone="error">{error}</Notice>}
      {result && (
        <KeyValue
          rows={[
            ["Uptime", result.uptime],
            ["Observed", localTime(result.observedAt)],
          ]}
        />
      )}
    </div>
  );
}
