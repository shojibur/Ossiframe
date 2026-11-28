//! `logs_save` (feature `tauri`): saves log text the user has on screen.
//!
//! Rust opens the native save dialog; the frontend supplies only a default
//! file name and the text, never a path. The dialog plugin's JavaScript
//! commands stay ungranted. Apps register [`COMMAND_NAMES`] explicitly and
//! add the dialog plugin.
use ossiframe_desktop::ipc::IpcError;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

/// Bare names of the commands, for `AppManifest::commands` and capability
/// `allow-` entries.
pub const COMMAND_NAMES: [&str; 1] = ["logs_save"];

/// Largest text saved.
pub const MAX_SAVE_BYTES: usize = 4 * 1024 * 1024;

fn invalid(field: &str, message: &str) -> IpcError {
    IpcError::Validation {
        field: field.into(),
        message: message.into(),
    }
}

/// `^[A-Za-z0-9._-]{1,80}$`, ending in `.log`.
pub fn valid_file_name(n: &str) -> bool {
    (1..=80).contains(&n.len())
        && n.ends_with(".log")
        && n.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn check(file_name: &str, text: &str) -> Result<(), IpcError> {
    if !valid_file_name(file_name) {
        return Err(invalid(
            "fileName",
            "must be 1 to 80 of A-Z a-z 0-9 . _ - and end in .log",
        ));
    }
    if text.len() > MAX_SAVE_BYTES {
        return Err(invalid("text", "text is larger than 4 MiB"));
    }
    Ok(())
}

/// Saves `text` where the user chooses. Resolves `false` when the user
/// cancels the dialog.
#[tauri::command]
pub async fn logs_save(app: AppHandle, file_name: String, text: String) -> Result<bool, IpcError> {
    check(&file_name, &text)?;
    // `blocking_save_file` waits for the dialog, which the plugin runs on the
    // main thread, so it runs on a blocking-pool thread.
    tauri::async_runtime::spawn_blocking(move || {
        let chosen = app
            .dialog()
            .file()
            .set_file_name(file_name)
            .add_filter("Log file", &["log", "txt"])
            .blocking_save_file();
        let Some(chosen) = chosen else {
            return Ok(false);
        };
        let path = chosen.into_path().map_err(|_| IpcError::OperationFailed {
            message: "the chosen location is not a file path".into(),
        })?;
        std::fs::write(&path, text.as_bytes()).map_err(|e| IpcError::OperationFailed {
            message: format!("could not save the log ({})", e.kind()),
        })?;
        Ok(true)
    })
    .await
    .map_err(|_| IpcError::Internal)?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_plain_and_end_in_log() {
        for ok in [
            "a.log",
            "nginx-error_2025-01-01.log",
            &format!("{}.log", "a".repeat(76)),
        ] {
            assert!(valid_file_name(ok), "{ok}");
        }
        for bad in [
            "",
            ".log.",
            "a.txt",
            "a/b.log",
            "..\\a.log",
            "a b.log",
            "a\n.log",
            "é.log",
            "/etc/x.log",
            &format!("{}.log", "a".repeat(77)),
        ] {
            assert!(!valid_file_name(bad), "{bad}");
        }
    }

    #[test]
    fn size_limit_and_name_are_checked_before_the_dialog() {
        assert!(check("a.log", "text").is_ok());
        assert!(check("a.log", &"x".repeat(MAX_SAVE_BYTES)).is_ok());
        assert!(check("a.log", &"x".repeat(MAX_SAVE_BYTES + 1)).is_err());
        assert!(check("../a.log", "x").is_err());
    }

    #[test]
    fn command_names_are_stable() {
        assert_eq!(COMMAND_NAMES, ["logs_save"]);
    }
}
