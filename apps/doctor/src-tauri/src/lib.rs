//! Ossiframe Doctor: read-only server discovery.
//!
//! The frontend can only call the shared typed commands from
//! `ossiframe-desktop`. None of them accepts a program, shell command, file
//! path to read, URL or privilege level. Doctor adds two report commands that
//! take a typed report request and never a path or file content. Its modules
//! are `linux-inventory`, `linux-audit`, `linux-monitoring` and
//! `linux-logs` (one `logs_save` command). It has no terminal (ADR-0008). The
//! optional AI copilot adds the
//! ten typed `ai_*` commands. Its tools are the read-only inventory and audit
//! operations listed explicitly in `run`.

use ossiframe_core::Registry;
use ossiframe_desktop::tauri_support::{AppSetup, commands, setup};
use ossiframe_mod_ai_assistant::{AiAssistant, commands as ai, tools};
use ossiframe_mod_linux_audit::{LinuxAudit, commands as audit};
use ossiframe_mod_linux_inventory::LinuxInventory;
use ossiframe_mod_linux_logs::{LinuxLogs, commands as logs};
use ossiframe_mod_linux_monitoring::LinuxMonitoring;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let registry = Registry::builder()
        .register(LinuxInventory)
        .register(LinuxAudit)
        .register(LinuxMonitoring)
        .register(LinuxLogs)
        .register(AiAssistant)
        .build()
        .expect("module registry");
    tauri::Builder::default()
        // Rust API only. No window is granted `dialog:` permissions, so the
        // plugin's JavaScript commands cannot be invoked.
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            setup(
                app,
                AppSetup {
                    db_file: "doctor.sqlite3",
                    registry,
                },
            )?;
            // Explicit allowlist: every tool is read-only. Nothing else is a tool.
            let mut allowed = tools::inventory::all();
            allowed.extend(tools::audit::all());
            ai::setup(app, allowed)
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
            audit::audit_build_report,
            audit::audit_save_report,
            logs::logs_save,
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
        .expect("error while running Ossiframe Doctor");
}

#[cfg(test)]
mod tests {
    use ossiframe_desktop::tauri_support::COMMAND_NAMES;
    use ossiframe_mod_ai_assistant::commands::COMMAND_NAMES as AI_COMMAND_NAMES;
    use ossiframe_mod_linux_logs::commands::COMMAND_NAMES as LOGS_COMMAND_NAMES;
    use std::collections::BTreeSet;

    fn kebab(name: &str) -> String {
        name.replace('_', "-")
    }

    const DOCTOR_COMMANDS: &[&str] = &ossiframe_mod_linux_audit::commands::COMMAND_NAMES;

    fn expected_commands() -> BTreeSet<String> {
        COMMAND_NAMES
            .iter()
            .chain(DOCTOR_COMMANDS)
            .chain(&AI_COMMAND_NAMES)
            .chain(&LOGS_COMMAND_NAMES)
            .map(|n| kebab(n))
            .collect()
    }

    #[test]
    fn capability_allows_exactly_the_shared_report_ai_and_logs_commands() {
        let text = include_str!("../capabilities/main.json");
        let json: serde_json::Value = serde_json::from_str(text).expect("capability json");
        let allowed: BTreeSet<String> = json["permissions"]
            .as_array()
            .expect("permissions array")
            .iter()
            .filter_map(|p| p.as_str())
            .filter_map(|p| p.strip_prefix("allow-"))
            .map(str::to_owned)
            .collect();
        assert_eq!(allowed, expected_commands());
    }

    #[test]
    fn build_manifest_lists_exactly_the_shared_report_ai_and_logs_commands() {
        let text = include_str!("../build.rs");
        for name in COMMAND_NAMES
            .iter()
            .chain(DOCTOR_COMMANDS)
            .chain(&AI_COMMAND_NAMES)
            .chain(&LOGS_COMMAND_NAMES)
        {
            assert!(
                text.contains(&format!("\"{name}\"")),
                "build.rs lacks {name}"
            );
        }
        assert_eq!(
            text.matches("        \"").count(),
            COMMAND_NAMES.len()
                + DOCTOR_COMMANDS.len()
                + AI_COMMAND_NAMES.len()
                + LOGS_COMMAND_NAMES.len()
        );
    }

    /// Every `ai_*` name in the handler, build manifest and capability is one
    /// of the module's eleven commands, and all eleven are present. Doctor adds no
    /// other copilot command.
    #[test]
    fn ai_commands_are_exactly_the_module_command_names() {
        let expected: BTreeSet<String> = AI_COMMAND_NAMES.iter().map(|n| (*n).to_owned()).collect();
        assert_eq!(expected.len(), 11);
        let handler = production_source();
        let build = include_str!("../build.rs");
        let capability = include_str!("../capabilities/main.json");
        // Names as they appear in each file: `ai::ai_x,` / `"ai_x",` / `"allow-ai-x"`.
        let names_in = |text: &str, prefix: &str, kebab_case: bool| -> BTreeSet<String> {
            text.match_indices(prefix)
                .map(|(i, _)| {
                    let rest = &text[i + prefix.len()..];
                    let end = rest
                        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
                        .unwrap_or(rest.len());
                    let name = format!("ai{}", &rest[..end]);
                    if kebab_case {
                        name.replace('-', "_")
                    } else {
                        name
                    }
                })
                .collect()
        };
        assert_eq!(names_in(handler, "ai::ai", false), expected);
        assert_eq!(names_in(build, "\"ai", false), expected);
        assert_eq!(names_in(capability, "\"allow-ai", true), expected);
    }

    #[test]
    fn ai_tools_are_inventory_and_audit_and_registered_by_the_assistant_module() {
        let handler = production_source();
        assert!(handler.contains("tools::inventory::all()"));
        assert!(handler.contains("tools::audit::all()"));
        assert!(handler.contains(".register(AiAssistant)"));
        // No other module's tools: only the two Doctor modules are listed.
        // Monitoring and logs operations are not copilot tools.
        assert_eq!(handler.matches("tools::").count(), 2);
    }

    // Provisioning boundary (S04).
    //
    // `PROVISION_COMMAND_NAMES` only exists when `ossiframe-desktop` is built
    // with its `provisioning` feature, which Doctor must not enable itself.
    // Doctor uses the assistant's `tauri` feature, not `records`, so Doctor
    // built alone does not enable it. Doctor never calls `provisioning::setup`,
    // registers no `provision_*` command and depends on neither
    // `ubuntu-provisioning` nor `app-deploy`. The names
    // are therefore read from the desktop crate's source text and cross-checked
    // against a hardcoded copy, so a renamed or added command fails here.
    //
    // Honest limits of this boundary:
    // - It rests on command registration (invoke handler, `build.rs` manifest,
    //   capability file), not on Cargo features. `cargo build --workspace`
    //   unifies features, so when Deploy is in the same build the
    //   `provisioning` code is compiled once and shared, including into the
    //   workspace artifacts for Doctor's library. Compiled-in code is not
    //   reachable from the frontend unless a command is registered and
    //   granted, and Doctor does neither. These tests check exactly that.
    // - They are text checks. They do not execute the Tauri runtime ACL.
    const HARDCODED_PROVISION_COMMANDS: &[&str] = &[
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
    ];

    fn provision_names_from_desktop_source() -> Vec<String> {
        let src = include_str!("../../../../crates/ossiframe-desktop/src/provisioning/commands.rs");
        let start = src
            .find("pub const PROVISION_COMMAND_NAMES")
            .expect("PROVISION_COMMAND_NAMES present");
        let body = &src[start..];
        let end = body.find("];").expect("end of list");
        body[..end]
            .lines()
            .filter_map(|l| l.trim().strip_prefix('"'))
            .filter_map(|l| l.strip_suffix("\","))
            .map(str::to_owned)
            .collect()
    }

    /// Production part of this file: everything before the test module.
    fn production_source() -> &'static str {
        let src = include_str!("lib.rs");
        &src[..src.find("#[cfg(test)]").expect("test module marker")]
    }

    #[test]
    fn hardcoded_provision_names_match_desktop_source() {
        assert_eq!(
            provision_names_from_desktop_source(),
            HARDCODED_PROVISION_COMMANDS
        );
    }

    #[test]
    fn no_provision_command_in_capability_manifest_or_handler() {
        let capability = include_str!("../capabilities/main.json");
        let build = include_str!("../build.rs");
        let handler = production_source();
        for name in HARDCODED_PROVISION_COMMANDS {
            for (what, text) in [
                ("capability", capability),
                ("build.rs", build),
                ("invoke handler source", handler),
            ] {
                assert!(!text.contains(name), "{what} contains {name}");
                assert!(
                    !text.contains(&kebab(name)),
                    "{what} contains {}",
                    kebab(name)
                );
            }
        }
        // Also catch any other provisioning-flavoured name or setup call.
        for (what, text) in [
            ("capability", capability),
            ("build.rs", build),
            ("invoke handler source", handler),
        ] {
            assert!(!text.contains("provision"), "{what} mentions provision");
        }
    }

    #[test]
    fn manifest_does_not_enable_provisioning_or_depend_on_it() {
        let toml = include_str!("../Cargo.toml");
        assert!(
            !toml.contains("provisioning"),
            "Cargo.toml mentions provisioning"
        );
        assert!(!toml.contains("ossiframe-mod-ubuntu-provisioning"));
        assert!(!toml.contains("ossiframe-deploy"));
        // Doctor enables only the `tauri` feature of the desktop crate.
        let line = toml
            .lines()
            .find(|l| l.starts_with("ossiframe-desktop"))
            .expect("ossiframe-desktop dependency");
        assert!(line.contains("features = [\"tauri\"]"), "{line}");
    }

    // Application deployment boundary (S05): `app_*` commands belong to Deploy.
    #[test]
    fn no_app_command_in_capability_manifest_or_handler() {
        for (what, text) in [
            ("capability", include_str!("../capabilities/main.json")),
            ("build.rs", include_str!("../build.rs")),
            ("invoke handler source", production_source()),
        ] {
            // A command name starts an identifier or a quoted string; the
            // `.app_manifest(` builder call in build.rs is not a command.
            for (i, _) in text.match_indices("app_") {
                let prev = text[..i].chars().next_back();
                let is_name_start =
                    !matches!(prev, Some(c) if c.is_alphanumeric() || c == '_' || c == '.');
                assert!(!is_name_start, "{what} contains an app_* name at byte {i}");
            }
            assert!(
                !text.contains("allow-app-"),
                "{what} grants an app-* command"
            );
        }
    }

    #[test]
    fn manifest_does_not_depend_on_app_deploy_module() {
        let toml = include_str!("../Cargo.toml");
        assert!(!toml.contains("ossiframe-mod-ubuntu-provisioning"));
        assert!(!toml.contains("ossiframe-mod-app-deploy"));
        assert!(!toml.contains("app_deploy"));
    }

    #[test]
    fn capability_has_no_dialog_or_fs_permissions() {
        let text = include_str!("../capabilities/main.json");
        let json: serde_json::Value = serde_json::from_str(text).expect("capability json");
        for p in json["permissions"].as_array().expect("permissions array") {
            let p = p.as_str().expect("permission string");
            assert!(
                !p.starts_with("dialog:") && !p.starts_with("fs:"),
                "forbidden permission {p}"
            );
        }
    }

    // Terminal boundary (S08, ADR-0008): Doctor has no interactive terminal.
    #[test]
    fn no_terminal_in_capability_manifest_or_handler() {
        for (what, text) in [
            ("capability", include_str!("../capabilities/main.json")),
            ("build.rs", include_str!("../build.rs")),
            ("invoke handler source", production_source()),
        ] {
            assert!(!text.contains("terminal_"), "{what} contains terminal_");
            assert!(!text.contains("terminal-"), "{what} contains terminal-");
            assert!(!text.contains("ssh_terminal"), "{what} names ssh_terminal");
        }
    }
    // Doctor has no terminal, so its release policy stays fully strict: no inline styles anywhere.
    #[test]
    fn release_policy_is_strict() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let csp = conf["app"]["security"]["csp"].as_str().unwrap();
        assert!(csp.contains("style-src 'self';"), "{csp}");
        assert!(
            !csp.contains("unsafe-inline") && !csp.contains("unsafe-eval"),
            "{csp}"
        );
        assert!(!csp.contains("style-src-elem"), "{csp}");
    }
    // File access boundary (S10, ADR-0009): Doctor has no SFTP file access.
    #[test]
    fn no_file_access_in_capability_manifest_or_handler() {
        for (what, text) in [
            ("capability", include_str!("../capabilities/main.json")),
            ("build.rs", include_str!("../build.rs")),
            ("invoke handler source", production_source()),
        ] {
            assert!(!text.contains("files_"), "{what} contains files_");
            assert!(!text.contains("allow-files-"), "{what} grants files-");
            assert!(
                !text.contains("ssh_filesystem"),
                "{what} names ssh_filesystem"
            );
            assert!(!text.contains("sftp"), "{what} mentions sftp");
        }
    }
    #[test]
    fn manifest_has_no_filesystem_module_or_feature() {
        let toml = include_str!("../Cargo.toml");
        assert!(!toml.contains("ssh-filesystem"));
        assert!(!toml.contains("sftp"));
        for line in toml.lines().filter(|l| l.starts_with("ossiframe-")) {
            assert!(!line.contains("\"files\""), "feature files enabled: {line}");
            assert!(!line.contains("\"write\""), "feature write enabled: {line}");
        }
    }
    // Tunnel boundary (S11, ADR-0010): Doctor has no port forwarding.
    #[test]
    fn no_tunnels_in_capability_manifest_or_handler() {
        for (what, text) in [
            ("capability", include_str!("../capabilities/main.json")),
            ("build.rs", include_str!("../build.rs")),
            ("invoke handler source", production_source()),
        ] {
            assert!(!text.contains("tunnel_"), "{what} contains tunnel_");
            assert!(!text.contains("allow-tunnel-"), "{what} grants tunnel-");
            assert!(!text.contains("ssh_tunnel"), "{what} names ssh_tunnel");
        }
    }
    #[test]
    fn manifest_has_no_tunnel_module_or_feature() {
        let toml = include_str!("../Cargo.toml");
        assert!(!toml.contains("ssh-tunnel"));
        for line in toml.lines().filter(|l| l.starts_with("ossiframe-")) {
            assert!(
                !line.contains("\"tunnels\""),
                "feature tunnels enabled: {line}"
            );
            assert!(
                !line.contains("\"forward\""),
                "feature forward enabled: {line}"
            );
        }
    }
    #[test]
    fn manifest_has_no_terminal_module_or_feature() {
        let toml = include_str!("../Cargo.toml");
        assert!(!toml.contains("ssh-terminal"));
        assert!(!toml.contains("ssh_terminal"));
        assert!(!toml.contains("terminal"), "Cargo.toml mentions terminal");
    }
    /// Reads the `features = [..]` of each ossiframe dependency line of
    /// `Cargo.toml` as text, independent of Cargo, and refuses `terminal`.
    #[test]
    fn ossiframe_dependency_features_exclude_terminal() {
        let toml = include_str!("../Cargo.toml");
        let mut seen = 0;
        for line in toml.lines().filter(|l| l.starts_with("ossiframe-")) {
            seen += 1;
            if let Some(start) = line.find("features") {
                let list = &line[start..];
                let list = &list[..list.find(']').expect("feature list end")];
                assert!(!list.contains("terminal"), "{line}");
            }
        }
        assert!(seen >= 5, "expected the ossiframe dependency lines");
        let desktop = toml
            .lines()
            .find(|l| l.starts_with("ossiframe-desktop"))
            .expect("ossiframe-desktop dependency");
        assert!(desktop.contains("features = [\"tauri\"]"), "{desktop}");
        // `ossiframe-ssh` is reached only through the desktop crate.
        assert!(!toml.contains("ossiframe-ssh"));
    }
    #[test]
    fn logs_save_is_the_only_dialog_user_besides_reports() {
        // The dialog plugin is initialised for Rust-side saves only.
        assert!(production_source().contains("tauri_plugin_dialog::init()"));
        assert!(production_source().contains("logs::logs_save,"));
        assert_eq!(LOGS_COMMAND_NAMES, ["logs_save"]);
    }
}
