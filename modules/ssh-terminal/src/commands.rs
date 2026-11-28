//! Tauri commands for the terminal (feature `tauri`). Apps that opt in
//! register them explicitly and list [`COMMAND_NAMES`] in their `build.rs`
//! and capability file. Doctor never does (ADR-0008).
//!
//! The frontend sends only what a terminal needs: a server id, a size, the
//! user's typed or pasted text and a session id. Output flows back through
//! the `Channel` given to `terminal_open`, as base64 bytes. Nothing here
//! logs, stores or forwards terminal data, and no error message contains it.
use ossiframe_desktop::ServerService;
use ossiframe_desktop::ipc::{IpcError, cap};
use ossiframe_desktop::tauri_support::commands::server_id as check_id;
use ossiframe_desktop::terminal::{
    CloseReason, OpenRequest, TerminalError, TerminalMessage, TerminalSink,
};
use serde::Serialize;
use std::sync::Arc;
use tauri::ipc::Channel;
use tauri::{Manager, Runtime, State, WindowEvent};

/// Bare names of the commands, for `AppManifest::commands` and capability
/// `allow-` entries.
pub const COMMAND_NAMES: [&str; 6] = [
    "terminal_open",
    "terminal_write",
    "terminal_ack",
    "terminal_resize",
    "terminal_close",
    "terminal_list",
];

type Svc<'a> = State<'a, ServerService>;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalInfoDto {
    pub session_id: String,
    pub opened_at: String,
}

/// A Tauri channel as a session sink.
struct ChannelSink(Channel<TerminalMessage>);

impl TerminalSink for ChannelSink {
    fn send(&self, msg: TerminalMessage) -> bool {
        self.0.send(msg).is_ok()
    }
}

fn map(e: TerminalError) -> IpcError {
    let bad = |message: &str| IpcError::Validation {
        field: "terminal".into(),
        message: message.into(),
    };
    match e {
        TerminalError::NotFound => IpcError::NotFound,
        TerminalError::Gone => IpcError::Cancelled,
        TerminalError::Shell(e) => e.into(),
        other @ (TerminalError::TooLarge
        | TerminalError::BadSize
        | TerminalError::ServerLimit
        | TerminalError::TotalLimit) => bad(&cap(&other.to_string())),
    }
}

/// Opens a terminal on a connected server. The first message on `on_event`
/// is `opened`; the last is `closed`.
#[tauri::command]
pub async fn terminal_open(
    svc: Svc<'_>,
    server_id: String,
    cols: u16,
    rows: u16,
    on_event: Channel<TerminalMessage>,
) -> Result<String, IpcError> {
    let id = check_id(&server_id)?;
    let target = svc.terminal_target(id)?;
    let req = OpenRequest {
        server_id: id.to_owned(),
        pin_sha256: target.pin_sha256,
        user: target.user,
        operation_active: target.operation_active,
        cols,
        rows,
    };
    svc.terminals()
        .open(req, target.conn, Arc::new(ChannelSink(on_event)))
        .await
        .map_err(map)
}

/// Sends the user's typed or pasted text, at most 64 KiB.
#[tauri::command]
pub async fn terminal_write(
    svc: Svc<'_>,
    session_id: String,
    data: String,
) -> Result<(), IpcError> {
    let sid = check_id(&session_id)?;
    svc.terminals()
        .write(sid, data.as_bytes())
        .await
        .map_err(map)
}

/// The view wrote `bytes` of output (xterm's write callback). Output waits
/// while too much is unacknowledged, so the view paces the server.
#[tauri::command]
pub async fn terminal_ack(svc: Svc<'_>, session_id: String, bytes: u32) -> Result<(), IpcError> {
    let sid = check_id(&session_id)?;
    svc.terminals().ack(sid, u64::from(bytes)).map_err(map)
}

#[tauri::command]
pub async fn terminal_resize(
    svc: Svc<'_>,
    session_id: String,
    cols: u16,
    rows: u16,
) -> Result<(), IpcError> {
    let sid = check_id(&session_id)?;
    svc.terminals().resize(sid, cols, rows).await.map_err(map)
}

#[tauri::command]
pub async fn terminal_close(svc: Svc<'_>, session_id: String) -> Result<(), IpcError> {
    let sid = check_id(&session_id)?;
    svc.terminals().close(sid).await;
    Ok(())
}

#[tauri::command]
pub async fn terminal_list(
    svc: Svc<'_>,
    server_id: String,
) -> Result<Vec<TerminalInfoDto>, IpcError> {
    let id = check_id(&server_id)?;
    Ok(svc
        .terminals()
        .list(id)
        .into_iter()
        .map(|t| TerminalInfoDto {
            session_id: t.session_id,
            opened_at: t.opened_at,
        })
        .collect())
}

/// Closes every terminal session when a window is destroyed (app exit).
/// Call after `ossiframe_desktop::tauri_support::setup`. Covers the windows
/// that exist at setup, which for an app is its configured main window.
pub fn setup<R: Runtime>(app: &mut tauri::App<R>) -> Result<(), Box<dyn std::error::Error>> {
    let terminals = app.state::<ServerService>().terminals();
    for window in app.webview_windows().into_values() {
        let terminals = terminals.clone();
        window.on_window_event(move |event| {
            if matches!(event, WindowEvent::Destroyed) {
                let terminals = terminals.clone();
                tauri::async_runtime::spawn(async move {
                    terminals.close_all(CloseReason::ClosedByUser).await;
                });
            }
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_names_are_unique_terminal_commands() {
        let mut names = COMMAND_NAMES.to_vec();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), COMMAND_NAMES.len());
        assert!(COMMAND_NAMES.iter().all(|n| n.starts_with("terminal_")));
    }

    #[test]
    fn terminal_errors_map_without_data() {
        assert!(matches!(map(TerminalError::NotFound), IpcError::NotFound));
        assert!(matches!(
            map(TerminalError::TooLarge),
            IpcError::Validation { .. }
        ));
        assert!(matches!(map(TerminalError::Gone), IpcError::Cancelled));
    }
}
