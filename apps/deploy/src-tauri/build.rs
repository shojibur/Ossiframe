fn main() {
    // Only these commands can be invoked, and only when a capability grants them.
    // Keep in sync with `ossiframe_desktop::tauri_support::COMMAND_NAMES` and
    // `ossiframe_desktop::provisioning::PROVISION_COMMAND_NAMES` and
    // `apps::APP_COMMAND_NAMES`, `ossiframe_mod_linux_logs::commands::COMMAND_NAMES` and
    // `ossiframe_mod_ssh_terminal::commands::COMMAND_NAMES` and the `ssh-filesystem` read and write
    // command lists and `ossiframe_mod_ssh_tunnel::commands::COMMAND_NAMES` (a unit test in src/lib.rs checks this list
    // and the capability file).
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
        // Provisioning.
        "provision_components",
        "provision_preflight",
        "provision_create_plan",
        "provision_approve_plan",
        "provision_cancel",
        "provision_reconcile",
        "provision_mark_resolved",
        "provision_release_stale_lock",
        "provision_get_operation",
        "provision_list_operations",
        // Application deployment (S05). Deploy only.
        "app_types",
        "app_list",
        "app_get",
        "app_create_plan",
        "app_redeploy_plan",
        "app_rollback_plan",
        "app_remove_plan",
        "app_enable_https_plan",
        "app_disable_https_plan",
        "app_https_status",
        "app_open_site",
        "app_forget",
        "app_approve_plan",
        "app_get_env",
        "app_set_env",
        "app_list_releases",
        "app_deploy_key_status",
        "app_check_access",
        "app_update_repo",
        // Log export (S08): backend save dialog.
        "logs_save",
        // Interactive terminal (S08, ADR-0008). Deploy only.
        "terminal_open",
        "terminal_write",
        "terminal_ack",
        "terminal_resize",
        "terminal_close",
        "terminal_list",
        // SFTP Files page (S10, ADR-0009). Deploy and opt-in apps only.
        "files_info",
        "files_list",
        "files_stat",
        "files_preview",
        "files_download",
        "files_transfers",
        "files_cancel",
        "files_set_mode",
        "files_pick_upload",
        "files_upload",
        "files_mkdir",
        "files_rename",
        "files_delete",
        // SSH tunnels (S11, ADR-0010). Local forwarding, 127.0.0.1 listeners only.
        "tunnel_list",
        "tunnel_save",
        "tunnel_delete",
        "tunnel_start",
        "tunnel_stop",
        "tunnel_suggest_port",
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
