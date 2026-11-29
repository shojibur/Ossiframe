// Typed wrappers for the `tunnel_*` IPC commands of the opt-in `ssh-tunnel` module (ADR-0010).
// Mirrors modules/ssh-tunnel/src/commands.rs and crates/ossiframe-desktop/src/tunnels.rs.
//
// Local port forwarding only. Listeners are always 127.0.0.1; no command takes a bind address.
// Forwarding is not read-only: clients used through a tunnel can change remote services.
import { call } from "./call";
export type TunnelPreset = "mysql" | "postgresql" | "redis" | "http" | "https" | "custom";
export type TunnelListenerState = "listening" | "stopped";
/** From the latest channel open. `untested` until a connection is made through the tunnel. */
export type TunnelDestinationState = "untested" | "reachable" | "refused";
export type TunnelStopReason = "stopped" | "disconnected";
export interface TunnelConfig {
  id: string;
  serverId: string;
  name: string;
  localPort: number;
  remoteHost: string;
  remotePort: number;
  preset: TunnelPreset;
}
export interface TunnelStatus {
  tunnelId: string;
  serverId: string;
  localPort: number;
  remoteHost: string;
  remotePort: number;
  /** Only says whether the local port is open, not whether the destination works. */
  listener: TunnelListenerState;
  destination: TunnelDestinationState;
  destinationMessage: string | null;
  destinationCheckedAt: string | null;
  openConnections: number;
  pendingOpens: number;
  totalConnections: number;
  rejectedConnections: number;
  bytesSent: number;
  bytesReceived: number;
  lastError: string | null;
  stopReason: TunnelStopReason | null;
  startedAt: string;
  stoppedAt: string | null;
}
export interface TunnelView {
  config: TunnelConfig;
  /** `null` if the tunnel has not run in this app session. */
  status: TunnelStatus | null;
}
export interface TunnelInput {
  name: string;
  localPort: number;
  remoteHost: string;
  remotePort: number;
  preset: TunnelPreset;
}
/** The only listen address. */
export const TUNNEL_LOOPBACK = "127.0.0.1";
/** Limits enforced again by the backend. */
export const TUNNEL_LIMITS = {
  minLocalPort: 1024,
  maxRunningPerServer: 8,
  maxRunningTotal: 16,
  maxConnectionsPerTunnel: 16,
  maxConnectionsTotal: 64,
  maxSavedPerServer: 32,
  maxNameChars: 64,
} as const;
/** UI presets: remote port and a suggested local port. */
export const TUNNEL_PRESETS: Record<TunnelPreset, { label: string; remotePort: number | null; localPort: number | null }> = {
  mysql: { label: "MySQL", remotePort: 3306, localPort: 13306 },
  postgresql: { label: "PostgreSQL", remotePort: 5432, localPort: 15432 },
  redis: { label: "Redis", remotePort: 6379, localPort: 16379 },
  http: { label: "HTTP", remotePort: 80, localPort: 18080 },
  https: { label: "HTTPS", remotePort: 443, localPort: 18443 },
  custom: { label: "Custom", remotePort: null, localPort: null },
};
export const tunnelApi = {
  list: (serverId: string) => call<TunnelView[]>("tunnel_list", { serverId }),
  /** Omit `tunnelId` to create. A running tunnel cannot be edited. */
  save: (serverId: string, input: TunnelInput, tunnelId?: string) =>
    call<TunnelConfig>("tunnel_save", { serverId, tunnelId: tunnelId ?? null, ...input }),
  /** Stops the tunnel first if it runs. */
  remove: (serverId: string, tunnelId: string) => call<void>("tunnel_delete", { serverId, tunnelId }),
  start: (serverId: string, tunnelId: string) => call<TunnelStatus>("tunnel_start", { serverId, tunnelId }),
  /** Resolves after the listener and every connection are closed. */
  stop: (serverId: string, tunnelId: string) => call<void>("tunnel_stop", { serverId, tunnelId }),
  /** A port that was free a moment ago (advisory). */
  suggestPort: () => call<number>("tunnel_suggest_port"),
};
