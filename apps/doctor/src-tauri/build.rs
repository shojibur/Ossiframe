fn main() {
    // Only these commands can be invoked, and only when a capability grants them.
    // Keep in sync with `ossiframe_desktop::tauri_support::COMMAND_NAMES`
    // plus the two Doctor report commands (a unit test in src/lib.rs checks
    // this list and the capability file).
    let commands = &[
        "list_servers",
        "add_server",
        "update_server",
        "remove_server",
        "connect_server",
        "disconnect_server",
        "trust_host_key",
        "replace_host_key",
        "cancel_operation",
        "run_operation",
        "poll_operation",
        "list_modules",
        "list_ssh_keys",
        // Doctor-only.
        "audit_build_report",
        "audit_save_report",
        // Log export (S08): backend save dialog.
        "logs_save",
        // AI copilot (S07). Optional; read-only tools only.
        "ai_get_settings",
        "ai_set_provider",
        "ai_set_key",
        "ai_delete_key",
        "ai_get_consent",
        "ai_set_consent",
        "ai_start",
        "ai_ask",
        "ai_cancel",
        "ai_clear",
        "ai_test_connection",
    ];
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(commands)),
    )
    .expect("failed to run tauri-build");
}
