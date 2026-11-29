//! Tauri commands for the Files page (feature `tauri`; write commands also
//! need `write`). Apps that opt in register them explicitly and list
//! [`READ_COMMAND_NAMES`] (and [`WRITE_COMMAND_NAMES`]) in their `build.rs`
//! and capability file. Doctor never does (ADR-0009).
//!
//! The frontend sends server ids, remote paths, names and tokens only. Local
//! files are chosen in dialogs that Rust opens, so the frontend never
//! supplies or receives a local path. No error message contains file data.
use ossiframe_desktop::ServerService;
use ossiframe_desktop::files::{
    EntryDetail, FilesError, FilesTarget, Listing, Mode, Preview, SftpError, TransferEvent,
    TransferInfo, TransferSink,
};
use ossiframe_desktop::ipc::{FilesReason, IpcError, cap};
use ossiframe_desktop::tauri_support::commands::server_id as check_id;
use serde::Serialize;
use std::sync::Arc;
use tauri::ipc::Channel;
use tauri::{AppHandle, Runtime, State};
use tauri_plugin_dialog::DialogExt;
/// Bare names of the read commands, for `AppManifest::commands` and
/// capability `allow-` entries.
pub const READ_COMMAND_NAMES: [&str; 8] = [
    "files_info",
    "files_list",
    "files_stat",
    "files_preview",
    "files_download",
    "files_transfers",
    "files_cancel",
    "files_set_mode",
];
/// Bare names of the write commands (feature `write`).
#[cfg(feature = "write")]
pub const WRITE_COMMAND_NAMES: [&str; 5] = [
    "files_pick_upload",
    "files_upload",
    "files_mkdir",
    "files_rename",
    "files_delete",
];
/// True when this build contains the write commands.
pub const WRITES_BUILT: bool = cfg!(feature = "write");
type Svc<'a> = State<'a, ServerService>;
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesInfoDto {
    pub home: String,
    pub user: String,
    pub mode: Mode,
    /// The app was built with write commands.
    pub writable: bool,
    /// The server supports atomic replace (needed to overwrite on upload).
    pub atomic_replace: bool,
}
/// A Tauri channel as a transfer sink.
struct ChannelSink(Channel<TransferEvent>);
impl TransferSink for ChannelSink {
    fn send(&self, event: TransferEvent) -> bool {
        self.0.send(event).is_ok()
    }
}
fn map(e: FilesError) -> IpcError {
    let files = |reason: FilesReason, e: &FilesError| IpcError::Files {
        reason,
        message: cap(&e.to_string()),
    };
    match &e {
        FilesError::Invalid { field, message } => IpcError::Validation {
            field: (*field).into(),
            message: cap(message),
        },
        FilesError::ConfirmationMismatch => IpcError::ConfirmationMismatch,
        FilesError::Open(x) => x.clone().into(),
        FilesError::Sftp(SftpError::ConnectionLost) => IpcError::ConnectionLost,
        FilesError::Sftp(SftpError::Timeout) => IpcError::CommandTimeout,
        FilesError::ReadOnly => files(FilesReason::ReadOnly, &e),
        FilesError::WriteNotBuilt => files(FilesReason::WriteNotBuilt, &e),
        FilesError::Busy => files(FilesReason::Busy, &e),
        FilesError::Protected => files(FilesReason::Protected, &e),
        FilesError::Exists => files(FilesReason::Exists, &e),
        FilesError::NotEmpty => files(FilesReason::NotEmpty, &e),
        FilesError::NotRegularFile => files(FilesReason::NotRegularFile, &e),
        FilesError::NotFound | FilesError::UnknownTransfer => files(FilesReason::NotFound, &e),
        FilesError::PermissionDenied => files(FilesReason::PermissionDenied, &e),
        FilesError::Unsupported => files(FilesReason::Unsupported, &e),
        FilesError::Limit(_) => files(FilesReason::Limit, &e),
        FilesError::ResultUnknown => files(FilesReason::ResultUnknown, &e),
        FilesError::NotUtf8 => files(FilesReason::NotUtf8, &e),
        FilesError::UnknownUpload => files(FilesReason::Expired, &e),
        FilesError::Sftp(_) | FilesError::Local(_) => files(FilesReason::Failed, &e),
    }
}
fn target(svc: &ServerService, server_id: &str) -> Result<FilesTarget, IpcError> {
    let id = check_id(server_id)?;
    Ok(svc.files_target(id)?)
}
/// Home directory, login user and the session mode. Opens the server's SFTP
/// session on first use.
#[tauri::command]
pub async fn files_info(svc: Svc<'_>, server_id: String) -> Result<FilesInfoDto, IpcError> {
    let t = target(&svc, &server_id)?;
    let i = svc.files().info(&t).await.map_err(map)?;
    Ok(FilesInfoDto {
        home: i.home,
        user: i.user,
        mode: i.mode,
        writable: WRITES_BUILT,
        atomic_replace: i.atomic_replace,
    })
}
#[tauri::command]
pub async fn files_list(
    svc: Svc<'_>,
    server_id: String,
    path: String,
) -> Result<Listing, IpcError> {
    let t = target(&svc, &server_id)?;
    svc.files().list(&t, &path).await.map_err(map)
}
#[tauri::command]
pub async fn files_stat(
    svc: Svc<'_>,
    server_id: String,
    path: String,
) -> Result<EntryDetail, IpcError> {
    let t = target(&svc, &server_id)?;
    svc.files().stat(&t, &path).await.map_err(map)
}
#[tauri::command]
pub async fn files_preview(
    svc: Svc<'_>,
    server_id: String,
    path: String,
) -> Result<Preview, IpcError> {
    let t = target(&svc, &server_id)?;
    svc.files().preview(&t, &path).await.map_err(map)
}
/// Switches the server's file session mode. Builds without the write
/// commands refuse read/write.
#[tauri::command]
pub async fn files_set_mode(svc: Svc<'_>, server_id: String, mode: Mode) -> Result<Mode, IpcError> {
    let t = target(&svc, &server_id)?;
    svc.files()
        .set_mode(&t, mode, WRITES_BUILT)
        .await
        .map_err(map)
}
/// Opens a save dialog for a remote regular file and starts the download.
/// Resolves with `None` if the user cancels the dialog.
#[tauri::command]
pub async fn files_download<R: Runtime>(
    app: AppHandle<R>,
    svc: Svc<'_>,
    server_id: String,
    path: String,
    on_event: Channel<TransferEvent>,
) -> Result<Option<TransferInfo>, IpcError> {
    let t = target(&svc, &server_id)?;
    let files = svc.files();
    let (name, _) = files.check_download(&t, &path).await.map_err(map)?;
    // `blocking_save_file` waits for the dialog, which the plugin runs on the
    // main thread, so it runs on a blocking-pool thread.
    let chosen = tauri::async_runtime::spawn_blocking(move || {
        app.dialog().file().set_file_name(name).blocking_save_file()
    })
    .await
    .map_err(|_| IpcError::Internal)?;
    let Some(chosen) = chosen else {
        return Ok(None);
    };
    let local = chosen.into_path().map_err(|_| IpcError::OperationFailed {
        message: "the chosen location is not a file path".into(),
    })?;
    // The save dialog asked the user before choosing an existing file.
    let replace = local.exists();
    files
        .start_download(&t, &path, local, replace, Arc::new(ChannelSink(on_event)))
        .await
        .map(Some)
        .map_err(map)
}
/// Running and finished transfers of a server, newest first.
#[tauri::command]
pub async fn files_transfers(
    svc: Svc<'_>,
    server_id: String,
) -> Result<Vec<TransferInfo>, IpcError> {
    let id = check_id(&server_id)?;
    Ok(svc.files().transfers(id))
}
#[tauri::command]
pub async fn files_cancel(svc: Svc<'_>, transfer_id: String) -> Result<(), IpcError> {
    let id = check_id(&transfer_id)?;
    svc.files().cancel(id).map_err(map)
}
#[cfg(feature = "write")]
pub use write::*;
#[cfg(feature = "write")]
mod write {
    use super::*;
    use ossiframe_desktop::files::UploadSelection;
    /// Opens a file dialog and keeps the chosen local file for one upload.
    /// Resolves with `None` if the user cancels the dialog.
    #[tauri::command]
    pub async fn files_pick_upload<R: Runtime>(
        app: AppHandle<R>,
        svc: Svc<'_>,
    ) -> Result<Option<UploadSelection>, IpcError> {
        let chosen =
            tauri::async_runtime::spawn_blocking(move || app.dialog().file().blocking_pick_file())
                .await
                .map_err(|_| IpcError::Internal)?;
        let Some(chosen) = chosen else {
            return Ok(None);
        };
        let local = chosen.into_path().map_err(|_| IpcError::OperationFailed {
            message: "the chosen file is not a file path".into(),
        })?;
        svc.files().select_upload(local).map(Some).map_err(map)
    }
    /// Uploads a picked file into `dir`. `overwrite` replaces an existing
    /// file atomically; the UI asks the user first.
    #[tauri::command]
    pub async fn files_upload(
        svc: Svc<'_>,
        server_id: String,
        dir: String,
        token: String,
        overwrite: bool,
        on_event: Channel<TransferEvent>,
    ) -> Result<TransferInfo, IpcError> {
        let t = target(&svc, &server_id)?;
        let token = check_id(&token)?;
        svc.files()
            .start_upload(&t, &dir, token, overwrite, Arc::new(ChannelSink(on_event)))
            .await
            .map_err(map)
    }
    #[tauri::command]
    pub async fn files_mkdir(
        svc: Svc<'_>,
        server_id: String,
        dir: String,
        name: String,
    ) -> Result<String, IpcError> {
        let t = target(&svc, &server_id)?;
        svc.files().mkdir(&t, &dir, &name).await.map_err(map)
    }
    /// Renames (same directory) or moves (other directory) an entry. Never
    /// overwrites.
    #[tauri::command]
    pub async fn files_rename(
        svc: Svc<'_>,
        server_id: String,
        from: String,
        to_dir: String,
        to_name: String,
    ) -> Result<String, IpcError> {
        let t = target(&svc, &server_id)?;
        svc.files()
            .rename(&t, &from, &to_dir, &to_name)
            .await
            .map_err(map)
    }
    /// Deletes a file, symlink or empty directory. `confirm` is the name the
    /// user typed.
    #[tauri::command]
    pub async fn files_delete(
        svc: Svc<'_>,
        server_id: String,
        path: String,
        confirm: String,
    ) -> Result<(), IpcError> {
        let t = target(&svc, &server_id)?;
        svc.files().delete(&t, &path, &confirm).await.map_err(map)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn command_names_are_unique_files_commands() {
        let mut names = READ_COMMAND_NAMES.to_vec();
        #[cfg(feature = "write")]
        names.extend(WRITE_COMMAND_NAMES);
        let n = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), n);
        assert!(names.iter().all(|c| c.starts_with("files_")));
        assert_eq!(WRITES_BUILT, cfg!(feature = "write"));
    }
    #[test]
    fn errors_map_to_typed_values_without_data() {
        assert!(matches!(
            map(FilesError::ReadOnly),
            IpcError::Files {
                reason: FilesReason::ReadOnly,
                ..
            }
        ));
        assert!(matches!(
            map(FilesError::ResultUnknown),
            IpcError::Files {
                reason: FilesReason::ResultUnknown,
                ..
            }
        ));
        assert!(matches!(
            map(FilesError::ConfirmationMismatch),
            IpcError::ConfirmationMismatch
        ));
        assert!(matches!(
            map(FilesError::Sftp(SftpError::ConnectionLost)),
            IpcError::ConnectionLost
        ));
        match map(FilesError::Sftp(SftpError::Failure("x".repeat(10_000)))) {
            IpcError::Files { message, .. } => {
                assert!(message.len() <= ossiframe_desktop::ipc::MAX_MESSAGE)
            }
            other => panic!("{other:?}"),
        }
    }
}
