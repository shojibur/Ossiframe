//! Ossiframe Deploy: server provisioning and application deployment.
//!
//! The frontend can only call the shared typed commands, the ten typed
//! `provision_*` commands from `ossiframe-desktop` and the fourteen typed
//! `app_*` commands of the `app-deploy` module. None of them accepts a program, shell
//! command, path, URL or privilege level. Modules are `linux-inventory`,
//! `ubuntu-provisioning` and `app-deploy` (the last one is reached only
//! through the `app_*` commands). The optional AI copilot adds ten typed `ai_*`
//! commands. Its tools are the read-only `linux-inventory` operations listed
//! explicitly in `run`; Deploy has no `linux-audit`. `linux-monitoring` and
//! `linux-logs` (the typed `logs_save` command) are read-only. The opt-in
//! `ssh-terminal` module adds six typed `terminal_*` commands (ADR-0008), and
//! the opt-in `ssh-filesystem` module thirteen typed `files_*` commands for
//! SFTP browsing and transfers as the SSH user (ADR-0009). The opt-in
//! `ssh-tunnel` module adds six typed `tunnel_*` commands for local port
//! forwarding with 127.0.0.1 listeners (ADR-0010).

use ossiframe_core::Registry;
use ossiframe_desktop::provisioning::commands as provision;
use ossiframe_desktop::tauri_support::{AppSetup, commands, setup};
use ossiframe_mod_ai_assistant::{AiAssistant, commands as ai, tools};
use ossiframe_mod_app_deploy::commands as apps;
use ossiframe_mod_linux_inventory::LinuxInventory;
use ossiframe_mod_linux_logs::{LinuxLogs, commands as logs};
use ossiframe_mod_linux_monitoring::LinuxMonitoring;
use ossiframe_mod_ssh_filesystem::{SshFilesystem, commands as files};
use ossiframe_mod_ssh_terminal::{SshTerminal, commands as terminal};
use ossiframe_mod_ssh_tunnel::{SshTunnel, commands as tunnel};
use ossiframe_mod_ubuntu_provisioning::UbuntuProvisioning;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let registry = Registry::builder()
        .register(LinuxInventory)
        .register(LinuxMonitoring)
        .register(LinuxLogs)
        .register(SshTerminal)
        .register(SshFilesystem)
        .register(SshTunnel)
        .register(UbuntuProvisioning)
        .register(AiAssistant)
        .build()
        .expect("module registry");
    tauri::Builder::default()
        // Rust API only (log export, file transfers). No window is granted `dialog:` permissions.
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            setup(
                app,
                AppSetup {
                    db_file: "deploy.sqlite3",
                    registry,
                },
            )?;
            apps::setup(app)?;
            terminal::setup(app)?;
            // Explicit allowlist: the read-only inventory tools only.
            ai::setup(app, tools::inventory::all())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_servers,
            commands::add_server,
            commands::update_server,
            commands::remove_server,
            commands::connect_server,
            commands::disconnect_server,
            commands::trust_host_key,
            commands::replace_host_key,
            commands::cancel_operation,
            commands::run_operation,
            commands::poll_operation,
            commands::list_modules,
            commands::list_ssh_keys,
            provision::provision_components,
            provision::provision_preflight,
            provision::provision_create_plan,
            provision::provision_approve_plan,
            provision::provision_cancel,
            provision::provision_reconcile,
            provision::provision_mark_resolved,
            provision::provision_release_stale_lock,
            provision::provision_get_operation,
            provision::provision_list_operations,
            apps::app_types,
            apps::app_list,
            apps::app_get,
            apps::app_create_plan,
            apps::app_redeploy_plan,
            apps::app_rollback_plan,
            apps::app_remove_plan,
            apps::app_enable_https_plan,
            apps::app_disable_https_plan,
            apps::app_https_status,
            apps::app_open_site,
            apps::app_forget,
            apps::app_approve_plan,
            apps::app_get_env,
            apps::app_set_env,
            apps::app_list_releases,
            apps::app_deploy_key_status,
            apps::app_check_access,
            apps::app_update_repo,
            logs::logs_save,
            terminal::terminal_open,
            terminal::terminal_write,
            terminal::terminal_ack,
            terminal::terminal_resize,
            terminal::terminal_close,
            terminal::terminal_list,
            files::files_info,
            files::files_list,
            files::files_stat,
            files::files_preview,
            files::files_download,
            files::files_transfers,
            files::files_cancel,
            files::files_set_mode,
            files::files_pick_upload,
            files::files_upload,
            files::files_mkdir,
            files::files_rename,
            files::files_delete,
            tunnel::tunnel_list,
            tunnel::tunnel_save,
            tunnel::tunnel_delete,
            tunnel::tunnel_start,
            tunnel::tunnel_stop,
            tunnel::tunnel_suggest_port,
            ai::ai_get_settings,
            ai::ai_set_provider,
            ai::ai_set_key,
            ai::ai_delete_key,
            ai::ai_get_consent,
            ai::ai_set_consent,
            ai::ai_start,
            ai::ai_ask,
            ai::ai_cancel,
            ai::ai_clear,
            ai::ai_test_connection,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Ossiframe Deploy");
}

#[cfg(test)]
mod tests {
    use ossiframe_desktop::provisioning::PROVISION_COMMAND_NAMES;
    use ossiframe_desktop::tauri_support::COMMAND_NAMES;
    use ossiframe_mod_ai_assistant::commands::COMMAND_NAMES as AI_COMMAND_NAMES;
    use ossiframe_mod_app_deploy::commands::APP_COMMAND_NAMES;
    use ossiframe_mod_linux_logs::commands::COMMAND_NAMES as LOGS_COMMAND_NAMES;
    use ossiframe_mod_ssh_filesystem::commands::{
        READ_COMMAND_NAMES as FILES_READ_COMMAND_NAMES,
        WRITE_COMMAND_NAMES as FILES_WRITE_COMMAND_NAMES,
    };
    use ossiframe_mod_ssh_terminal::commands::COMMAND_NAMES as TERMINAL_COMMAND_NAMES;
    use ossiframe_mod_ssh_tunnel::commands::COMMAND_NAMES as TUNNEL_COMMAND_NAMES;
    use std::collections::BTreeSet;

    fn kebab(name: &str) -> String {
        name.replace('_', "-")
    }

    fn expected_commands() -> BTreeSet<String> {
        COMMAND_NAMES
            .iter()
            .chain(PROVISION_COMMAND_NAMES)
            .chain(APP_COMMAND_NAMES)
            .chain(&AI_COMMAND_NAMES)
            .chain(&LOGS_COMMAND_NAMES)
            .chain(&TERMINAL_COMMAND_NAMES)
            .chain(&FILES_READ_COMMAND_NAMES)
            .chain(&FILES_WRITE_COMMAND_NAMES)
            .chain(&TUNNEL_COMMAND_NAMES)
            .map(|n| kebab(n))
            .collect()
    }

    fn permissions() -> Vec<String> {
        let text = include_str!("../capabilities/main.json");
        let json: serde_json::Value = serde_json::from_str(text).expect("capability json");
        json["permissions"]
            .as_array()
            .expect("permissions array")
            .iter()
            .map(|p| p.as_str().expect("permission string").to_owned())
            .collect()
    }

    #[test]
    fn capability_allows_exactly_the_shared_provision_app_ai_logs_and_terminal_commands() {
        let allowed: BTreeSet<String> = permissions()
            .iter()
            .filter_map(|p| p.strip_prefix("allow-"))
            .map(str::to_owned)
            .collect();
        assert_eq!(allowed, expected_commands());
        assert_eq!(
            permissions().len(),
            expected_commands().len() + 1,
            "only core:event:default besides the allow- entries"
        );
    }

    #[test]
    fn build_manifest_lists_exactly_the_shared_provision_app_ai_logs_and_terminal_commands() {
        let text = include_str!("../build.rs");
        for name in COMMAND_NAMES
            .iter()
            .chain(PROVISION_COMMAND_NAMES)
            .chain(APP_COMMAND_NAMES)
            .chain(&AI_COMMAND_NAMES)
            .chain(&LOGS_COMMAND_NAMES)
            .chain(&TERMINAL_COMMAND_NAMES)
            .chain(&FILES_READ_COMMAND_NAMES)
            .chain(&FILES_WRITE_COMMAND_NAMES)
            .chain(&TUNNEL_COMMAND_NAMES)
        {
            assert!(
                text.contains(&format!("\"{name}\"")),
                "build.rs lacks {name}"
            );
        }
        assert_eq!(
            text.matches("        \"").count(),
            COMMAND_NAMES.len()
                + PROVISION_COMMAND_NAMES.len()
                + APP_COMMAND_NAMES.len()
                + AI_COMMAND_NAMES.len()
                + LOGS_COMMAND_NAMES.len()
                + TERMINAL_COMMAND_NAMES.len()
                + FILES_READ_COMMAND_NAMES.len()
                + FILES_WRITE_COMMAND_NAMES.len()
                + TUNNEL_COMMAND_NAMES.len()
        );
    }

    #[test]
    fn handler_registers_exactly_the_files_read_and_write_commands() {
        let src = include_str!("lib.rs");
        let prod = &src[..src.find("#[cfg(test)]").expect("test module marker")];
        for name in FILES_READ_COMMAND_NAMES
            .iter()
            .chain(&FILES_WRITE_COMMAND_NAMES)
        {
            assert!(
                prod.contains(&format!("files::{name},")),
                "handler lacks {name}"
            );
        }
        assert_eq!(
            prod.matches("files::files_").count(),
            FILES_READ_COMMAND_NAMES.len() + FILES_WRITE_COMMAND_NAMES.len()
        );
    }
    #[test]
    fn handler_registers_exactly_the_tunnel_commands() {
        let src = include_str!("lib.rs");
        let prod = &src[..src.find("#[cfg(test)]").expect("test module marker")];
        for name in TUNNEL_COMMAND_NAMES {
            assert!(
                prod.contains(&format!("tunnel::{name},")),
                "handler lacks {name}"
            );
        }
        assert_eq!(
            prod.matches("tunnel::tunnel_").count(),
            TUNNEL_COMMAND_NAMES.len()
        );
    }
    #[test]
    fn handler_registers_exactly_the_ai_commands_and_the_inventory_tools() {
        let src = include_str!("lib.rs");
        let prod = &src[..src.find("#[cfg(test)]").expect("test module marker")];
        for name in AI_COMMAND_NAMES {
            assert!(
                prod.contains(&format!("ai::{name},")),
                "handler lacks {name}"
            );
        }
        assert_eq!(prod.matches("ai::ai_").count(), AI_COMMAND_NAMES.len());
        assert!(prod.contains("tools::inventory::all()"));
        // Deploy has no linux-audit, so no audit tools.
        assert!(!prod.contains("tools::audit"));
        assert_eq!(prod.matches("tools::").count(), 1);
    }

    #[test]
    fn capability_has_no_dialog_fs_or_shell_permissions() {
        for p in permissions() {
            assert!(
                !p.starts_with("dialog:") && !p.starts_with("fs:") && !p.starts_with("shell:"),
                "forbidden permission {p}"
            );
        }
    }

    #[test]
    fn manifest_has_no_doctor_or_audit_dependency_and_only_the_dialog_plugin() {
        let toml = include_str!("../Cargo.toml");
        assert!(!toml.contains("ossiframe-doctor"));
        assert!(!toml.contains("linux-audit"));
        // The dialog plugin is used from Rust only (`logs_save`).
        assert_eq!(toml.matches("tauri-plugin").count(), 1);
        assert!(toml.contains("tauri-plugin-dialog"));
    }
    /// The terminal, logs and shared commands appear in the handler, the
    /// build manifest and the capability, and the three lists agree.
    #[test]
    fn handler_build_and_capability_lists_match_for_terminal_logs_and_shared() {
        let src = include_str!("lib.rs");
        let prod = &src[..src.find("#[cfg(test)]").expect("test module marker")];
        let build = include_str!("../build.rs");
        let granted: BTreeSet<String> = permissions()
            .iter()
            .filter_map(|p| p.strip_prefix("allow-"))
            .map(str::to_owned)
            .collect();
        for name in TERMINAL_COMMAND_NAMES
            .iter()
            .chain(&LOGS_COMMAND_NAMES)
            .chain(COMMAND_NAMES)
        {
            assert!(prod.contains(&format!("::{name},")), "handler lacks {name}");
            assert!(
                build.contains(&format!("\"{name}\",")),
                "build.rs lacks {name}"
            );
            assert!(granted.contains(&kebab(name)), "capability lacks {name}");
        }
        assert_eq!(
            prod.matches("terminal::terminal_").count(),
            TERMINAL_COMMAND_NAMES.len()
        );
        assert_eq!(prod.matches("logs::logs_save").count(), 1);
        assert!(prod.contains(".register(SshTerminal)"));
        assert!(prod.contains("terminal::setup(app)"));
        assert!(prod.contains("tauri_plugin_dialog::init()"));
        // The AI tools stay the read-only inventory operations.
        assert_eq!(prod.matches("tools::").count(), 1);
    }

    #[test]
    fn app_identity_is_deploy_specific() {
        let conf = include_str!("../tauri.conf.json");
        assert!(conf.contains("\"identifier\": \"dev.ossiframe.deploy\""));
        assert!(conf.contains("\"freezePrototype\": true"));
        assert!(conf.contains("default-src 'none'"));
    }

    /// Deploy has the terminal. xterm adds <style> elements at run time, and without this the release
    /// build shows the terminal in the wrong font and without colours. Only style elements are allowed:
    /// style attributes, scripts and eval stay blocked.
    #[test]
    fn release_policy_allows_inline_style_elements_for_the_terminal_and_nothing_else() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let csp = conf["app"]["security"]["csp"].as_str().unwrap();
        let directive = |name: &str| {
            csp.split(';')
                .map(str::trim)
                .find(|d| d.split(' ').next() == Some(name))
                .unwrap_or_default()
                .to_owned()
        };
        assert_eq!(directive("default-src"), "default-src 'none'");
        assert_eq!(directive("script-src"), "script-src 'self'");
        assert_eq!(directive("style-src"), "style-src 'self'");
        assert_eq!(
            directive("style-src-elem"),
            "style-src-elem 'self' 'unsafe-inline'"
        );
        assert!(!csp.contains("unsafe-eval"), "{csp}");
    }
}
