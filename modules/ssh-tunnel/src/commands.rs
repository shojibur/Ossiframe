//! Tauri commands for the Tunnels page (feature `tauri`). Apps that opt in
//! register them explicitly and list [`COMMAND_NAMES`] in their `build.rs`
//! and capability file. Doctor never does (ADR-0010).
//!
//! The frontend sends server ids, tunnel ids, names, ports and a remote
//! host. No command accepts a bind address: listeners are always
//! `127.0.0.1`. Every command that names a tunnel checks that it belongs to
//! the given server.
use ossiframe_desktop::ServerService;
use ossiframe_desktop::ipc::{IpcError, TunnelReason, cap};
use ossiframe_desktop::store::{StoreError, TunnelConfigRecord, TunnelSave};
use ossiframe_desktop::tauri_support::commands::server_id as check_id;
use ossiframe_desktop::tunnels::{TunnelError, TunnelSpec, TunnelStatus, parse_name, parse_preset};
use serde::Serialize;
use tauri::State;
/// Bare names of the commands, for `AppManifest::commands` and capability
/// `allow-` entries.
pub const COMMAND_NAMES: [&str; 6] = [
    "tunnel_list",
    "tunnel_save",
    "tunnel_delete",
    "tunnel_start",
    "tunnel_stop",
    "tunnel_suggest_port",
];
type Svc<'a> = State<'a, ServerService>;
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TunnelConfigDto {
    pub id: String,
    pub server_id: String,
    pub name: String,
    pub local_port: u16,
    pub remote_host: String,
    pub remote_port: u16,
    pub preset: String,
}
impl From<TunnelConfigRecord> for TunnelConfigDto {
    fn from(r: TunnelConfigRecord) -> Self {
        Self {
            id: r.id,
            server_id: r.server_id,
            name: r.name,
            local_port: r.local_port,
            remote_host: r.remote_host,
            remote_port: r.remote_port,
            preset: r.preset,
        }
    }
}
/// A saved tunnel and, if it ran in this session, its status.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TunnelView {
    pub config: TunnelConfigDto,
    pub status: Option<TunnelStatus>,
}
fn tunnel_err(reason: TunnelReason, message: &str) -> IpcError {
    IpcError::Tunnel {
        reason,
        message: cap(message),
    }
}
/// `names` resolves the id of a running tunnel that holds a port.
fn map(e: TunnelError, names: impl Fn(&str) -> Option<String>) -> IpcError {
    match &e {
        TunnelError::Invalid { field, message } => IpcError::Validation {
            field: (*field).into(),
            message: cap(message),
        },
        TunnelError::PortInUse { port, by } => {
            let message = match by.as_deref().and_then(&names) {
                Some(name) => format!("port {port} is used by the running tunnel \"{name}\""),
                None => e.to_string(),
            };
            tunnel_err(TunnelReason::PortInUse, &message)
        }
        TunnelError::Limit(m) => tunnel_err(TunnelReason::Limit, m),
        TunnelError::AlreadyRunning => tunnel_err(TunnelReason::Running, &e.to_string()),
        TunnelError::Bind(_) => tunnel_err(TunnelReason::Failed, &e.to_string()),
    }
}
fn storage(e: StoreError) -> IpcError {
    match e {
        StoreError::NotFound => IpcError::NotFound,
        other => IpcError::Storage {
            message: cap(&other.to_string()),
        },
    }
}
/// The saved tunnel `tunnel_id`, if it belongs to `server_id`.
fn owned(
    svc: &ServerService,
    server_id: &str,
    tunnel_id: &str,
) -> Result<TunnelConfigRecord, IpcError> {
    let tunnel_id = check_id(tunnel_id)?;
    let rec = svc.store().get_tunnel(tunnel_id).map_err(storage)?;
    if rec.server_id != server_id {
        return Err(IpcError::NotFound);
    }
    Ok(rec)
}
fn name_of(svc: &ServerService) -> impl Fn(&str) -> Option<String> + '_ {
    |id| svc.store().get_tunnel(id).ok().map(|r| r.name)
}
/// Saved tunnels of a server with their status in this session.
#[tauri::command]
pub async fn tunnel_list(svc: Svc<'_>, server_id: String) -> Result<Vec<TunnelView>, IpcError> {
    let id = check_id(&server_id)?;
    let statuses = svc.tunnels().status(id);
    let configs = svc.store().list_tunnels(id).map_err(storage)?;
    Ok(configs
        .into_iter()
        .map(|c| TunnelView {
            status: statuses.iter().find(|s| s.tunnel_id == c.id).cloned(),
            config: c.into(),
        })
        .collect())
}
/// Creates (`tunnel_id` absent) or updates a saved tunnel. A running tunnel
/// cannot be edited.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn tunnel_save(
    svc: Svc<'_>,
    server_id: String,
    tunnel_id: Option<String>,
    name: String,
    local_port: u16,
    remote_host: String,
    remote_port: u16,
    preset: String,
) -> Result<TunnelConfigDto, IpcError> {
    let sid = check_id(&server_id)?;
    svc.store().get(sid).map_err(storage)?;
    let name = parse_name(&name).map_err(|e| map(e, |_| None))?;
    let preset = parse_preset(&preset).map_err(|e| map(e, |_| None))?;
    let spec =
        TunnelSpec::parse(local_port, &remote_host, remote_port).map_err(|e| map(e, |_| None))?;
    let id = match tunnel_id {
        Some(t) => {
            let rec = owned(&svc, sid, &t)?;
            if svc.tunnels().is_running(&rec.id) {
                return Err(tunnel_err(
                    TunnelReason::Running,
                    "stop the tunnel before editing it",
                ));
            }
            rec.id
        }
        None => uuid::Uuid::new_v4().to_string(),
    };
    let rec = TunnelConfigRecord {
        id: id.clone(),
        server_id: sid.to_owned(),
        name,
        local_port: spec.local_port(),
        remote_host: spec.remote_host().to_owned(),
        remote_port: spec.remote_port(),
        preset,
        created_at: String::new(),
        updated_at: String::new(),
    };
    match svc.store().save_tunnel(&rec).map_err(storage)? {
        TunnelSave::Saved => {}
        TunnelSave::PortTaken { name } => {
            return Err(tunnel_err(
                TunnelReason::PortInUse,
                &format!("port {local_port} is already used by the saved tunnel \"{name}\""),
            ));
        }
        TunnelSave::Limit => {
            return Err(tunnel_err(
                TunnelReason::Limit,
                "at most 32 saved tunnels per server",
            ));
        }
    }
    svc.store().get_tunnel(&id).map(Into::into).map_err(storage)
}
/// Stops the tunnel if it runs, then deletes it.
#[tauri::command]
pub async fn tunnel_delete(
    svc: Svc<'_>,
    server_id: String,
    tunnel_id: String,
) -> Result<(), IpcError> {
    let sid = check_id(&server_id)?;
    let rec = owned(&svc, sid, &tunnel_id)?;
    svc.tunnels().stop(&rec.id).await;
    svc.tunnels().forget(&rec.id);
    svc.store().delete_tunnel(&rec.id).map_err(storage)?;
    Ok(())
}
/// Starts a saved tunnel on a connected server.
#[tauri::command]
pub async fn tunnel_start(
    svc: Svc<'_>,
    server_id: String,
    tunnel_id: String,
) -> Result<TunnelStatus, IpcError> {
    let sid = check_id(&server_id)?;
    let rec = owned(&svc, sid, &tunnel_id)?;
    let spec = TunnelSpec::parse(rec.local_port, &rec.remote_host, rec.remote_port)
        .map_err(|e| map(e, |_| None))?;
    let target = svc.tunnel_target(sid)?;
    svc.tunnels()
        .start(target, &rec.id, spec)
        .await
        .map_err(|e| map(e, name_of(&svc)))
}
/// Stops a tunnel. Returns after its listener and connections are closed.
#[tauri::command]
pub async fn tunnel_stop(
    svc: Svc<'_>,
    server_id: String,
    tunnel_id: String,
) -> Result<(), IpcError> {
    let sid = check_id(&server_id)?;
    let rec = owned(&svc, sid, &tunnel_id)?;
    svc.tunnels().stop(&rec.id).await;
    Ok(())
}
/// A local port that was free a moment ago (advisory).
#[tauri::command]
pub async fn tunnel_suggest_port(svc: Svc<'_>) -> Result<u16, IpcError> {
    svc.tunnels().suggest_port().map_err(|e| map(e, |_| None))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn command_names_are_unique_tunnel_commands() {
        let mut names = COMMAND_NAMES.to_vec();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), COMMAND_NAMES.len());
        assert!(COMMAND_NAMES.iter().all(|n| n.starts_with("tunnel_")));
    }
    #[test]
    fn errors_map_to_typed_values() {
        let named = |id: &str| (id == "a").then(|| "MySQL".to_owned());
        match map(
            TunnelError::PortInUse {
                port: 13306,
                by: Some("a".into()),
            },
            named,
        ) {
            IpcError::Tunnel {
                reason: TunnelReason::PortInUse,
                message,
            } => {
                assert!(message.contains("MySQL"), "{message}")
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            map(TunnelError::PortInUse { port: 1, by: None }, |_| None),
            IpcError::Tunnel {
                reason: TunnelReason::PortInUse,
                ..
            }
        ));
        assert!(matches!(
            map(TunnelError::Limit("x".into()), |_| None),
            IpcError::Tunnel {
                reason: TunnelReason::Limit,
                ..
            }
        ));
        assert!(matches!(
            map(
                TunnelError::Invalid {
                    field: "remoteHost",
                    message: "bad".into()
                },
                |_| None
            ),
            IpcError::Validation { .. }
        ));
    }
}
