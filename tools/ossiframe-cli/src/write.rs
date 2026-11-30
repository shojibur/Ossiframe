//! Writes the generated app: render into a temporary sibling directory, then
//! move it into place. Any failure removes the temporary directory and leaves
//! the target untouched.
use crate::plan::{GIT_URL, OssiframeSource, ResolvedModule};
use crate::render::{self, Tokens};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum WriteError {
    #[error("{0}")]
    Msg(String),
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path}: {source}")]
    Render {
        path: String,
        source: render::RenderError,
    },
}

fn msg<T>(s: impl Into<String>) -> Result<T, WriteError> {
    Err(WriteError::Msg(s.into()))
}

trait IoCtx<T> {
    fn at(self, p: &Path) -> Result<T, WriteError>;
}
impl<T> IoCtx<T> for std::io::Result<T> {
    fn at(self, p: &Path) -> Result<T, WriteError> {
        self.map_err(|source| WriteError::Io {
            path: p.to_path_buf(),
            source,
        })
    }
}

/// Everything the writer needs, already validated.
pub struct Job<'a> {
    pub repo_root: &'a Path,
    pub target: &'a Path,
    pub source: &'a OssiframeSource,
    pub modules: &'a [ResolvedModule],
    pub tokens: &'a Tokens,
    /// Written as `ossiframe.json` (with the managed hashes) by `generate`.
    pub record: Option<&'a crate::record::Record>,
}

fn skipped(name: &str) -> bool {
    matches!(
        name,
        "node_modules" | "dist" | ".vite" | "target" | ".DS_Store"
    ) || name.ends_with(".tsbuildinfo")
}

/// Copies a tree. With `tokens` text files are rendered; otherwise bytes are
/// copied as they are. Symlinks are refused. `skip_top` names are skipped at
/// the top level only.
fn copy_tree(
    src: &Path,
    dst: &Path,
    tokens: Option<&Tokens>,
    skip_top: &[&str],
) -> Result<(), WriteError> {
    fs::create_dir_all(dst).at(dst)?;
    for entry in fs::read_dir(src).at(src)? {
        let entry = entry.at(src)?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            return msg(format!("non UTF-8 file name under {}", src.display()));
        };
        if skipped(name) || skip_top.contains(&name) {
            continue;
        }
        let from = entry.path();
        // Template manifests holding tokens are not valid TOML, so the
        // template stores them as `Cargo.toml.tmpl` (Cargo would scan them in
        // a git checkout). Rendered output gets the real name.
        let out_name = match (tokens, name) {
            (Some(_), "Cargo.toml.tmpl") => "Cargo.toml",
            _ => name,
        };
        let to = dst.join(out_name);
        let ft = entry.file_type().at(&from)?;
        if ft.is_symlink() {
            return msg(format!("refusing to copy symlink {}", from.display()));
        }
        if ft.is_dir() {
            copy_tree(&from, &to, tokens, &[])?;
        } else {
            let bytes = fs::read(&from).at(&from)?;
            let out = match tokens {
                Some(t) => {
                    render::render_bytes(&bytes, t).map_err(|source| WriteError::Render {
                        path: from.display().to_string(),
                        source,
                    })?
                }
                None => bytes,
            };
            fs::write(&to, out).at(&to)?;
        }
    }
    Ok(())
}

/// Module UIs import each other as `../../<id>/ui/...` in the repository;
/// copied into `src/modules/<id>/` the same file is `../<id>/...`. Rewrites
/// those imports, for selected modules only, in the copied TypeScript.
fn rewrite_module_imports(dir: &Path, modules: &[ResolvedModule]) -> Result<(), WriteError> {
    for entry in fs::read_dir(dir).at(dir)? {
        let p = entry.at(dir)?.path();
        if p.is_dir() {
            rewrite_module_imports(&p, modules)?;
            continue;
        }
        let ts = p.extension().is_some_and(|e| e == "ts" || e == "tsx");
        if !ts {
            continue;
        }
        let text = fs::read_to_string(&p).at(&p)?;
        let mut out = text.clone();
        for m in modules {
            let id = m.id().as_str();
            out = out
                .replace(&format!("\"../../{id}/ui/"), &format!("\"../{id}/"))
                .replace(&format!("\"../../{id}/ui\""), &format!("\"../{id}\""));
        }
        if out != text {
            fs::write(&p, out).at(&p)?;
        }
    }
    Ok(())
}
/// Reads `key = "value"` pairs from the `[workspace.package]` section.
fn workspace_package(root_manifest: &str) -> Vec<(String, String)> {
    let mut in_sec = false;
    let mut out = Vec::new();
    for line in root_manifest.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_sec = t == "[workspace.package]";
        } else if in_sec && let Some((k, v)) = t.split_once('=') {
            out.push((k.trim().to_owned(), v.trim().trim_matches('"').to_owned()));
        }
    }
    out
}

/// Makes the example crate's manifest standalone: concrete package fields in
/// place of workspace inheritance, `ossiframe-core` from the app's source, and
/// its own workspace root so no parent workspace is searched.
pub fn standalone_example_manifest(
    manifest: &str,
    workspace_pkg: &[(String, String)],
    source: &OssiframeSource,
) -> Result<String, WriteError> {
    let mut out = String::new();
    for line in manifest.lines() {
        let t = line.trim();
        if let Some(key) = t
            .strip_suffix(".workspace = true")
            .or_else(|| t.strip_suffix(".workspace=true"))
        {
            let key = key.trim();
            let Some((_, v)) = workspace_pkg.iter().find(|(k, _)| k == key) else {
                return msg(format!("example manifest inherits unknown field '{key}'"));
            };
            out.push_str(&format!("{key} = \"{v}\"\n"));
        } else if t.starts_with("ossiframe-core") && t.contains('=') {
            out.push_str(&render::dep_line(
                "ossiframe-core",
                source,
                "crates/ossiframe-core",
                "",
            ));
            out.push('\n');
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.push_str("\n[workspace]\n");
    Ok(out)
}

/// Fails if a generated manifest inherits from a workspace, or (git mode) has
/// a `path` dependency other than `../modules/...` inside the app.
pub fn check_manifest(rel: &str, text: &str, source: &OssiframeSource) -> Result<(), WriteError> {
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('#') {
            continue;
        }
        let squeezed: String = t.chars().filter(|c| !c.is_whitespace()).collect();
        if squeezed.contains("workspace=true") {
            return msg(format!(
                "{rel}: workspace inheritance in generated manifest"
            ));
        }
        if matches!(source, OssiframeSource::Git { .. }) {
            let mut rest = t;
            while let Some(i) = rest.find("path") {
                let before_ok = rest[..i]
                    .chars()
                    .next_back()
                    .is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '-'));
                let after = rest[i + 4..].trim_start();
                if before_ok && let Some(val) = after.strip_prefix('=') {
                    let val = val.trim_start();
                    if !val.starts_with("\"../modules/") {
                        return msg(format!(
                            "{rel}: standalone manifest has a path dependency outside ../modules/"
                        ));
                    }
                }
                rest = &rest[i + 4..];
            }
        }
    }
    Ok(())
}

fn find_manifests(dir: &Path, base: &Path, out: &mut Vec<PathBuf>) -> Result<(), WriteError> {
    for e in fs::read_dir(dir).at(dir)? {
        let e = e.at(dir)?;
        let p = e.path();
        let name = e.file_name();
        if e.file_type().at(&p)?.is_dir() {
            if name != "node_modules" && name != "packages" {
                find_manifests(&p, base, out)?;
            }
        } else if name == "Cargo.toml" {
            out.push(p.strip_prefix(base).unwrap_or(&p).to_path_buf());
        }
    }
    Ok(())
}

/// The Ossiframe MIT license, embedded at build time.
const OSSIFRAME_LICENSE: &str = include_str!("../../../LICENSE");

/// Text of `OSSIFRAME-LICENSE`: a note naming every copied Ossiframe
/// directory (taken from what `build` copies), then the MIT text.
fn license_file(modules: &[ResolvedModule]) -> String {
    let mut dirs = vec!["packages/ui".to_owned(), "packages/client".to_owned()];
    for m in modules.iter().filter(|m| !m.entry.local) {
        let id = m.id().as_str();
        if m.entry.ui_dir.is_some() {
            dirs.push(format!("src/modules/{id}"));
        }
        if m.entry.is_example {
            dirs.push(format!("modules/{id}"));
        }
    }
    let mut out = String::from(
        "This project contains source copied from Ossiframe, which is licensed under the MIT License below.\nThe following directories are copied from Ossiframe:\n\n",
    );
    for d in &dirs {
        out.push_str(&format!("- {d}\n"));
    }
    out.push_str("\nThe license of the rest of this project is yours to choose.\n\n---\n\n");
    out.push_str(OSSIFRAME_LICENSE);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

fn build(job: &Job, tmp: &Path) -> Result<(), WriteError> {
    let root = job.repo_root;
    // 1. Starter template.
    let starter = root.join("templates/starter");
    if !starter.is_dir() {
        return msg(format!("template not found at {}", starter.display()));
    }
    copy_tree(&starter, tmp, Some(job.tokens), &[])?;
    // 2. Vendored shared packages.
    for pkg in ["ui", "client"] {
        let from = root.join("packages").join(pkg);
        if !from.is_dir() {
            return msg(format!("package not found at {}", from.display()));
        }
        copy_tree(&from, &tmp.join("packages").join(pkg), None, &[])?;
    }
    // 3. Module UI folders and the example crate. Local modules are
    // developer-owned and already in the project: never copied.
    for m in job.modules.iter().filter(|m| !m.entry.local) {
        let id = m.id().as_str();
        if let Some(ui) = m.entry.ui_dir {
            let from = root.join(ui);
            if !from.is_dir() {
                return msg(format!("module ui not found at {}", from.display()));
            }
            let to = tmp.join("src/modules").join(id);
            copy_tree(&from, &to, None, &[])?;
            rewrite_module_imports(&to, job.modules)?;
        }
        if m.entry.is_example {
            let from = root.join(m.entry.crate_dir);
            let to = tmp.join("modules").join(id);
            copy_tree(&from, &to, None, &["ui", "Cargo.toml"])?;
            let manifest = fs::read_to_string(from.join("Cargo.toml")).at(&from)?;
            let root_manifest = fs::read_to_string(root.join("Cargo.toml")).at(root)?;
            let text = standalone_example_manifest(
                &manifest,
                &workspace_package(&root_manifest),
                job.source,
            )?;
            fs::write(to.join("Cargo.toml"), text).at(&to)?;
        }
    }
    // Copied Ossiframe source is always present (shared packages).
    let lic = tmp.join("OSSIFRAME-LICENSE");
    fs::write(&lic, license_file(job.modules)).at(&lic)?;
    // 4. Mode notice in the README.
    let readme = tmp.join("README.md");
    if readme.is_file() {
        let notice = match job.source {
            OssiframeSource::Local { root } => format!(
                "\n> **Local testing only; remove before sharing.** This app was generated with `--ossiframe-local` and its Ossiframe dependencies are `path` entries into `{}`.\n",
                root.display()
            ),
            OssiframeSource::Git { rev } => format!(
                "\n> Ossiframe is pinned to commit `{rev}` of {GIT_URL}. Standalone builds work only if that commit is published there.\n"
            ),
        };
        let mut text = fs::read_to_string(&readme).at(&readme)?;
        text.push_str(&notice);
        fs::write(&readme, text).at(&readme)?;
    }
    // 5. Manifest checks.
    let mut manifests = Vec::new();
    find_manifests(tmp, tmp, &mut manifests)?;
    for rel in manifests {
        let text = fs::read_to_string(tmp.join(&rel)).at(&rel)?;
        check_manifest(&rel.display().to_string(), &text, job.source)?;
    }
    Ok(())
}

/// Writes the project record last, with the hashes of what was rendered.
fn write_record(job: &Job, dir: &Path) -> Result<(), WriteError> {
    let Some(rec) = job.record else {
        return Ok(());
    };
    let mut rec = rec.clone();
    rec.managed = crate::record::managed_hashes(dir).map_err(|e| WriteError::Msg(e.to_string()))?;
    let p = dir.join(crate::record::RECORD_FILE);
    fs::write(&p, rec.to_json()).at(&p)
}
/// Renders the full app into `dir`, which must not exist. Used to stage
/// project updates; the caller compares and applies.
pub fn render_to(job: &Job, dir: &Path) -> Result<(), WriteError> {
    fs::create_dir_all(dir).at(dir)?;
    build(job, dir)
}
/// Renders into `<parent>/.<name>.ossiframe-tmp-<pid>` and renames it to the
/// target. The target must be absent or an empty directory.
pub fn generate(job: &Job) -> Result<(), WriteError> {
    let target = job.target;
    let Some(name) = target.file_name().and_then(|n| n.to_str()) else {
        return msg("target directory needs a plain final path component");
    };
    let parent = match target.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    fs::create_dir_all(&parent).at(&parent)?;
    let tmp = parent.join(format!(".{name}.ossiframe-tmp-{}", std::process::id()));
    fs::create_dir(&tmp).at(&tmp)?;
    let result = build(job, &tmp)
        .and_then(|()| write_record(job, &tmp))
        .and_then(|()| {
            // Re-check right before moving: absent or empty only.
            crate::validate::check_target_dir(target)
                .map_err(|e| WriteError::Msg(e.to_string()))?;
            if target.is_dir() {
                fs::remove_dir(target).at(target)?;
            }
            fs::rename(&tmp, target).at(target)
        });
    if result.is_err() {
        let _ = fs::remove_dir_all(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git() -> OssiframeSource {
        OssiframeSource::Git {
            rev: "a".repeat(40),
        }
    }

    #[test]
    fn standalone_check_allows_only_modules_paths() {
        let ok = "x = { path = \"../modules/ports\" }\n[workspace]\n";
        assert!(check_manifest("c", ok, &git()).is_ok());
        for bad in [
            "x = { path = \"/abs/crates/x\" }",
            "x = { path = \"../../crates/x\" }",
            "x = {path=\"../crates/x\"}",
            "version.workspace = true",
            "x = { workspace = true }",
        ] {
            assert!(check_manifest("c", bad, &git()).is_err(), "{bad}");
        }
        // Local mode may use absolute paths but still not inherit.
        let local = OssiframeSource::Local { root: "/w".into() };
        assert!(check_manifest("c", "x = { path = \"/w/crates/x\" }", &local).is_ok());
        assert!(check_manifest("c", "edition.workspace = true", &local).is_err());
    }

    #[test]
    fn example_manifest_becomes_standalone() {
        let m = "[package]\nname = \"p\"\nversion.workspace = true\nedition.workspace = true\n[dependencies]\nossiframe-core = { version = \"0.1.0\", path = \"../../crates/ossiframe-core\" }\n";
        let ws = vec![
            ("version".to_owned(), "0.1.0".to_owned()),
            ("edition".to_owned(), "2024".to_owned()),
        ];
        let out = standalone_example_manifest(m, &ws, &git()).unwrap();
        assert!(out.contains("version = \"0.1.0\"") && out.contains("edition = \"2024\""));
        assert!(out.contains("ossiframe-core = { git = "), "{out}");
        assert!(
            !out.contains("path") && !out.contains(".workspace"),
            "{out}"
        );
        check_manifest("c", &out, &git()).unwrap();
    }

    #[test]
    fn license_lists_the_copied_audit_ui() {
        use crate::plan::{catalog, resolve_modules};
        let ids = [ossiframe_core::ModuleId::parse("linux-audit").unwrap()];
        let modules = resolve_modules(&catalog(), &ids, false).unwrap();
        let lic = license_file(&modules);
        assert!(lic.contains("- src/modules/linux-inventory\n"));
        assert!(lic.contains("- src/modules/linux-audit\n"), "{lic}");
    }

    /// Generates an app with the given modules into a temp dir and returns the
    /// dir. Caller removes it.
    fn generate_with(tag: &str, mods: &[&str]) -> PathBuf {
        generate_files(tag, mods, false)
    }
    fn generate_files(tag: &str, mods: &[&str], file_write: bool) -> PathBuf {
        use crate::plan::{catalog, check_privileged, resolve_modules};
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let base = std::env::temp_dir().join(format!("ossiframe-cli-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let src = git();
        let ids: Vec<_> = mods
            .iter()
            .map(|m| ossiframe_core::ModuleId::parse(m).unwrap())
            .collect();
        let modules = resolve_modules(&catalog(), &ids, false).unwrap();
        check_privileged(&modules, mods.contains(&"ubuntu-provisioning")).unwrap();
        crate::plan::check_terminal(&modules, mods.contains(&"ssh-terminal")).unwrap();
        let files = mods.contains(&"ssh-filesystem");
        crate::plan::check_files(&modules, files, file_write).unwrap();
        crate::plan::check_tunnels(&modules, mods.contains(&"ssh-tunnel")).unwrap();
        let tokens = render::starter_tokens(
            "Acme Ops",
            "dev.example.acme",
            "acme-ops",
            "acme_ops",
            &src,
            &modules,
            file_write,
        );
        let job = Job {
            repo_root: &root,
            target: &base.join("app"),
            source: &src,
            modules: &modules,
            tokens: &tokens,
            record: None,
        };
        generate(&job).unwrap();
        base
    }

    fn read(base: &Path, rel: &str) -> String {
        fs::read_to_string(base.join("app").join(rel)).unwrap()
    }

    #[test]
    fn default_output_has_no_provisioning_and_keeps_license_notice() {
        let base = generate_with("noprov", &["linux-inventory"]);
        for rel in [
            "src-tauri/Cargo.toml",
            "src-tauri/build.rs",
            "src-tauri/capabilities/main.json",
            "src-tauri/src/lib.rs",
            "src/modules.ts",
            "README.md",
        ] {
            assert!(!read(&base, rel).contains("provision"), "{rel}");
        }
        for rel in [
            "src-tauri/Cargo.toml",
            "src-tauri/build.rs",
            "src-tauri/capabilities/main.json",
            "src-tauri/src/lib.rs",
            "src/modules.ts",
            "src/App.tsx",
        ] {
            let text = read(&base, rel);
            for needle in ["ai_", "ai-assistant", "ai_assistant", "Copilot"] {
                assert!(!text.contains(needle), "{rel} contains {needle}");
            }
        }
        assert!(!base.join("app/src/modules/ai-assistant").exists());
        assert!(!base.join("app/src/modules/ubuntu-provisioning").exists());
        assert!(read(&base, "OSSIFRAME-LICENSE").contains("MIT License"));
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn provisioning_output_has_feature_commands_ui_and_license_listing() {
        let base = generate_with("prov", &["ubuntu-provisioning"]);
        let cargo = read(&base, "src-tauri/Cargo.toml");
        assert!(
            cargo.contains("features = [\"tauri\", \"provisioning\"]"),
            "{cargo}"
        );
        assert!(cargo.contains("ossiframe-mod-ubuntu-provisioning = { git = "));
        let lib = read(&base, "src-tauri/src/lib.rs");
        assert!(lib.contains("provisioning::setup(app, Arc::new("));
        assert!(lib.contains("PROVISION_COMMAND_NAMES"));
        let build = read(&base, "src-tauri/build.rs");
        let cap = read(&base, "src-tauri/capabilities/main.json");
        serde_check(&cap);
        for n in ossiframe_desktop_names() {
            assert!(lib.contains(&format!("provision::{n},")), "handler {n}");
            assert!(build.contains(&format!("\"{n}\",")), "build {n}");
            let perm = format!("\"allow-{}\"", n.replace('_', "-"));
            assert!(cap.contains(&perm), "capability {n}");
        }
        assert!(
            base.join("app/src/modules/ubuntu-provisioning/index.ts")
                .is_file()
        );
        assert!(read(&base, "src/modules.ts").contains("ui_ubuntu_provisioning"));
        let lic = read(&base, "OSSIFRAME-LICENSE");
        assert!(lic.contains("- src/modules/ubuntu-provisioning\n"), "{lic}");
        assert!(lic.contains("MIT License"));
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn ai_assistant_output_has_feature_commands_ui_and_license_listing() {
        let base = generate_with("ai", &["ai-assistant"]);
        let cargo = read(&base, "src-tauri/Cargo.toml");
        assert!(
            cargo.contains("ossiframe-mod-ai-assistant = { git = "),
            "{cargo}"
        );
        assert!(cargo.contains("features = [\"tauri\"] }"), "{cargo}");
        assert!(cargo.contains("ossiframe-mod-linux-inventory = { git = "));
        let lib = read(&base, "src-tauri/src/lib.rs");
        let build = read(&base, "src-tauri/build.rs");
        let cap = read(&base, "src-tauri/capabilities/main.json");
        assert!(lib.contains(".register(ossiframe_mod_ai_assistant::AiAssistant)"));
        assert!(lib.contains("ossiframe_mod_ai_assistant::commands::setup(app, ossiframe_mod_ai_assistant::tools::inventory::all())"), "{lib}");
        assert!(lib.contains("tools::inventory::all()"));
        assert!(!lib.contains("tools::audit"), "no linux-audit selected");
        assert!(lib.contains(")?;\n"), "setup result is propagated");
        serde_check(&cap);
        let names = ai_command_names();
        assert_eq!(names.len(), 10);
        for n in &names {
            assert!(
                lib.contains(&format!("ossiframe_mod_ai_assistant::commands::{n},")),
                "handler {n}"
            );
            assert!(build.contains(&format!("\"{n}\",")), "build {n}");
            assert!(
                cap.contains(&format!("\"allow-{}\"", n.replace('_', "-"))),
                "capability {n}"
            );
        }
        assert!(
            !lib.contains("provision")
                && !build.contains("provision")
                && !cap.contains("provision")
        );
        assert!(base.join("app/src/modules/ai-assistant/index.ts").is_file());
        assert!(
            base.join("app/src/modules/ai-assistant/CopilotProvider.tsx")
                .is_file()
        );
        assert!(read(&base, "src/modules.ts").contains("ui_ai_assistant"));
        let app = read(&base, "src/App.tsx");
        assert!(app.contains("<CopilotProvider>") && app.contains("</CopilotProvider>"));
        assert!(app.contains("from \"./modules/ai-assistant\""));
        let lic = read(&base, "OSSIFRAME-LICENSE");
        assert!(lic.contains("- src/modules/ai-assistant\n"), "{lic}");
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn ai_assistant_with_linux_audit_lists_audit_tools() {
        let base = generate_with("aiaudit", &["ai-assistant", "linux-audit"]);
        let lib = read(&base, "src-tauri/src/lib.rs");
        assert!(
            lib.contains("tools.extend(ossiframe_mod_ai_assistant::tools::audit::all());"),
            "{lib}"
        );
        fs::remove_dir_all(&base).unwrap();
    }

    /// The ten names, read from the module source.
    #[test]
    fn monitoring_output_has_ui_and_no_new_commands_or_dependencies() {
        let base = generate_with("mon", &["linux-monitoring"]);
        assert!(
            base.join("app/src/modules/linux-monitoring/index.ts")
                .is_file()
        );
        assert!(read(&base, "src/modules.ts").contains("ui_linux_monitoring"));
        let cargo = read(&base, "src-tauri/Cargo.toml");
        assert!(cargo.contains("ossiframe-mod-linux-monitoring = { git = "));
        assert!(
            !cargo.contains("tauri-plugin")
                && !cargo.contains("features = [\"tauri\"] }\nossiframe-mod")
        );
        for rel in [
            "src-tauri/src/lib.rs",
            "src-tauri/build.rs",
            "src-tauri/capabilities/main.json",
            "package.json",
        ] {
            let text = read(&base, rel);
            for needle in [
                "logs",
                "terminal",
                "plugin_dialog",
                "plugin-dialog",
                "xterm",
            ] {
                assert!(!text.contains(needle), "{rel} contains {needle}");
            }
        }
        assert!(read(&base, "OSSIFRAME-LICENSE").contains("- src/modules/linux-monitoring\n"));
        fs::remove_dir_all(&base).unwrap();
    }
    #[test]
    fn logs_output_has_save_command_dialog_plugin_and_no_terminal() {
        let base = generate_with("logs", &["linux-logs"]);
        let cargo = read(&base, "src-tauri/Cargo.toml");
        assert!(
            cargo.contains("ossiframe-mod-linux-logs = { git = "),
            "{cargo}"
        );
        assert!(cargo.contains("features = [\"tauri\"] }"), "{cargo}");
        assert!(cargo.contains("tauri-plugin-dialog = \"2\""));
        let lib = read(&base, "src-tauri/src/lib.rs");
        assert!(lib.contains(".register(ossiframe_mod_linux_logs::LinuxLogs)"));
        assert!(lib.contains(".plugin(tauri_plugin_dialog::init())"));
        assert!(lib.contains("ossiframe_mod_linux_logs::commands::logs_save,"));
        assert!(lib.contains("LOGS_COMMAND_NAMES"));
        assert!(read(&base, "src-tauri/build.rs").contains("\"logs_save\","));
        let cap = read(&base, "src-tauri/capabilities/main.json");
        assert!(cap.contains("\"allow-logs-save\"\n"), "{cap}");
        assert!(!cap.contains("dialog:"));
        serde_check(&cap);
        assert!(read(&base, "src/modules.ts").contains("ui_linux_logs"));
        assert!(
            base.join("app/src/modules/linux-logs/LogsPage.tsx")
                .is_file()
        );
        for rel in [
            "src-tauri/src/lib.rs",
            "src-tauri/build.rs",
            "src-tauri/capabilities/main.json",
            "package.json",
        ] {
            let text = read(&base, rel);
            assert!(
                !text.contains("terminal") && !text.contains("xterm"),
                "{rel}"
            );
        }
        fs::remove_dir_all(&base).unwrap();
    }
    #[test]
    fn terminal_output_has_commands_setup_xterm_and_ui_but_no_dialog() {
        let base = generate_with("term", &["ssh-terminal"]);
        let cargo = read(&base, "src-tauri/Cargo.toml");
        assert!(
            cargo.contains("ossiframe-mod-ssh-terminal = { git = "),
            "{cargo}"
        );
        assert!(cargo.contains("features = [\"tauri\"] }"), "{cargo}");
        assert!(!cargo.contains("tauri-plugin"));
        let lib = read(&base, "src-tauri/src/lib.rs");
        assert!(lib.contains(".register(ossiframe_mod_ssh_terminal::SshTerminal)"));
        assert!(
            lib.contains("ossiframe_mod_ssh_terminal::commands::setup(app)\n"),
            "{lib}"
        );
        assert!(!lib.contains("dialog") && !lib.contains("logs"));
        let build = read(&base, "src-tauri/build.rs");
        let cap = read(&base, "src-tauri/capabilities/main.json");
        for n in ["open", "write", "resize", "close", "list"] {
            let n = format!("terminal_{n}");
            assert!(
                lib.contains(&format!("ossiframe_mod_ssh_terminal::commands::{n},")),
                "{n}"
            );
            assert!(build.contains(&format!("\"{n}\",")), "{n}");
            assert!(
                cap.contains(&format!("\"allow-{}\"", n.replace('_', "-"))),
                "{n}"
            );
        }
        serde_check(&cap);
        // xterm adds style elements at run time: this app (and only apps like it) allows them.
        let conf = read(&base, "src-tauri/tauri.conf.json");
        serde_json::from_str::<serde_json::Value>(&conf).expect("tauri.conf.json is valid JSON");
        assert!(
            conf.contains("style-src 'self'; style-src-elem 'self' 'unsafe-inline'; img-src"),
            "{conf}"
        );
        assert!(
            conf.contains("script-src 'self';") && !conf.contains("unsafe-eval"),
            "{conf}"
        );
        let pkg = read(&base, "package.json");
        assert!(
            pkg.contains("\"@xterm/xterm\"") && pkg.contains("\"@xterm/addon-fit\""),
            "{pkg}"
        );
        assert!(read(&base, "src/modules.ts").contains("ui_ssh_terminal"));
        assert!(
            base.join("app/src/modules/ssh-terminal/TerminalPage.tsx")
                .is_file()
        );
        assert!(read(&base, "OSSIFRAME-LICENSE").contains("- src/modules/ssh-terminal\n"));
        fs::remove_dir_all(&base).unwrap();
    }
    const WRITE_NAMES: [&str; 5] = [
        "files_pick_upload",
        "files_upload",
        "files_mkdir",
        "files_rename",
        "files_delete",
    ];
    const READ_NAMES: [&str; 8] = [
        "files_info",
        "files_list",
        "files_stat",
        "files_preview",
        "files_download",
        "files_transfers",
        "files_cancel",
        "files_set_mode",
    ];
    #[test]
    fn files_only_output_has_read_commands_dialog_and_no_write_names() {
        let base = generate_files("files-ro", &["ssh-filesystem"], false);
        let cargo = read(&base, "src-tauri/Cargo.toml");
        assert!(
            cargo.contains("ossiframe-mod-ssh-filesystem = { git = "),
            "{cargo}"
        );
        assert!(cargo.contains("features = [\"tauri\"] }"), "{cargo}");
        assert!(cargo.contains("tauri-plugin-dialog = \"2\""), "{cargo}");
        let lib = read(&base, "src-tauri/src/lib.rs");
        assert!(lib.contains(".register(ossiframe_mod_ssh_filesystem::SshFilesystem)"));
        assert!(lib.contains(".plugin(tauri_plugin_dialog::init())"));
        let build = read(&base, "src-tauri/build.rs");
        let cap = read(&base, "src-tauri/capabilities/main.json");
        for n in READ_NAMES {
            assert!(
                lib.contains(&format!("ossiframe_mod_ssh_filesystem::commands::{n},")),
                "{n}"
            );
            assert!(build.contains(&format!("\"{n}\",")), "{n}");
            assert!(
                cap.contains(&format!("\"allow-{}\"", n.replace('_', "-"))),
                "{n}"
            );
        }
        assert!(!cap.contains("dialog:"));
        serde_check(&cap);
        for (rel, text) in [
            ("Cargo.toml", &cargo),
            ("lib.rs", &lib),
            ("build.rs", &build),
            ("main.json", &cap),
        ] {
            for n in WRITE_NAMES {
                assert!(
                    !text.contains(n) && !text.contains(&n.replace('_', "-")),
                    "{rel} has {n}"
                );
            }
            assert!(
                !text.contains("WRITE_COMMAND_NAMES") && !text.contains("\"write\""),
                "{rel}"
            );
        }
        assert!(read(&base, "src/modules.ts").contains("ui_ssh_filesystem"));
        assert!(read(&base, "OSSIFRAME-LICENSE").contains("- src/modules/ssh-filesystem\n"));
        assert!(!lib.contains("terminal") && !lib.contains("logs"));
        fs::remove_dir_all(&base).unwrap();
    }
    #[test]
    fn files_write_output_has_all_thirteen_commands() {
        let base = generate_files("files-rw", &["ssh-filesystem"], true);
        let cargo = read(&base, "src-tauri/Cargo.toml");
        assert!(cargo.contains("features = [\"write\"] }"), "{cargo}");
        let lib = read(&base, "src-tauri/src/lib.rs");
        let build = read(&base, "src-tauri/build.rs");
        let cap = read(&base, "src-tauri/capabilities/main.json");
        for n in READ_NAMES.iter().chain(&WRITE_NAMES) {
            assert!(
                lib.contains(&format!("ossiframe_mod_ssh_filesystem::commands::{n},")),
                "{n}"
            );
            assert!(build.contains(&format!("\"{n}\",")), "{n}");
            assert!(
                cap.contains(&format!("\"allow-{}\"", n.replace('_', "-"))),
                "{n}"
            );
        }
        assert!(lib.contains("WRITE_COMMAND_NAMES as FILES_WRITE_COMMAND_NAMES"));
        serde_check(&cap);
        fs::remove_dir_all(&base).unwrap();
    }
    const TUNNEL_NAMES: [&str; 6] = [
        "tunnel_list",
        "tunnel_save",
        "tunnel_delete",
        "tunnel_start",
        "tunnel_stop",
        "tunnel_suggest_port",
    ];
    #[test]
    fn tunnel_output_has_all_six_commands_in_handler_build_and_capability() {
        let base = generate_with("tun", &["ssh-tunnel"]);
        let cargo = read(&base, "src-tauri/Cargo.toml");
        assert!(
            cargo.contains("ossiframe-mod-ssh-tunnel = { git = "),
            "{cargo}"
        );
        assert!(cargo.contains("features = [\"tauri\"] }"), "{cargo}");
        assert!(!cargo.contains("tauri-plugin-dialog"), "{cargo}");
        let lib = read(&base, "src-tauri/src/lib.rs");
        assert!(lib.contains(".register(ossiframe_mod_ssh_tunnel::SshTunnel)"));
        assert!(lib.contains("COMMAND_NAMES as TUNNEL_COMMAND_NAMES"));
        let build = read(&base, "src-tauri/build.rs");
        let cap = read(&base, "src-tauri/capabilities/main.json");
        for n in TUNNEL_NAMES {
            assert!(
                lib.contains(&format!("ossiframe_mod_ssh_tunnel::commands::{n},")),
                "{n}"
            );
            assert!(build.contains(&format!("\"{n}\",")), "{n}");
            assert!(
                cap.contains(&format!("\"allow-{}\"", n.replace('_', "-"))),
                "{n}"
            );
        }
        assert!(cap.contains("(ADR-0010)"), "{cap}");
        serde_check(&cap);
        assert!(read(&base, "src/modules.ts").contains("ui_ssh_tunnel"));
        assert!(read(&base, "OSSIFRAME-LICENSE").contains("- src/modules/ssh-tunnel\n"));
        fs::remove_dir_all(&base).unwrap();
    }
    #[test]
    fn outputs_without_tunnels_have_no_tunnel_text() {
        let base = generate_with("notun", &["linux-inventory", "ai-assistant"]);
        for rel in [
            "src-tauri/Cargo.toml",
            "src-tauri/src/lib.rs",
            "src-tauri/build.rs",
            "src-tauri/capabilities/main.json",
        ] {
            let text = read(&base, rel);
            assert!(
                !text.contains("tunnel_") && !text.contains("allow-tunnel-"),
                "{rel} has tunnel text"
            );
        }
        assert!(!base.join("app/src/modules/ssh-tunnel").exists());
        fs::remove_dir_all(&base).unwrap();
    }
    #[test]
    fn default_and_other_outputs_have_no_xterm_or_terminal_text() {
        let base = generate_with("noterm", &["linux-inventory", "ai-assistant"]);
        for rel in [
            "src-tauri/src/lib.rs",
            "src-tauri/build.rs",
            "src-tauri/capabilities/main.json",
            "src-tauri/Cargo.toml",
            "package.json",
            "src/modules.ts",
        ] {
            let text = read(&base, rel);
            for needle in [
                "terminal",
                "xterm",
                "logs",
                "plugin_dialog",
                "plugin-dialog",
            ] {
                assert!(!text.contains(needle), "{rel} contains {needle}");
            }
        }
        assert!(!base.join("app/src/modules/ssh-terminal").exists());
        // Without the terminal the release policy stays strict.
        let conf = read(&base, "src-tauri/tauri.conf.json");
        assert!(!conf.contains("style-src-elem"), "{conf}");
        assert!(conf.contains("style-src 'self'; img-src"), "{conf}");
        fs::remove_dir_all(&base).unwrap();
    }
    fn ai_command_names() -> Vec<String> {
        let src = fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../modules/ai-assistant/src/commands.rs"),
        )
        .unwrap();
        let block = src
            .split("pub const COMMAND_NAMES: [&str; 10] = [")
            .nth(1)
            .unwrap();
        block
            .split("];")
            .next()
            .unwrap()
            .split('"')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect()
    }

    /// The capability file must stay valid JSON (comma placement).
    fn serde_check(cap: &str) {
        assert!(cap.contains("\"allow-list-modules\","), "{cap}");
        assert!(!cap.contains(",\n  ]"), "trailing comma: {cap}");
    }

    /// The ten names the generator writes, read from the template-side list.
    fn ossiframe_desktop_names() -> Vec<String> {
        let src = fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../crates/ossiframe-desktop/src/provisioning/commands.rs"),
        )
        .unwrap();
        let block = src
            .split("PROVISION_COMMAND_NAMES: &[&str] = &[")
            .nth(1)
            .unwrap();
        let block = block.split("];").next().unwrap();
        let names: Vec<String> = block
            .split('"')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect();
        assert_eq!(names.len(), 10);
        names
    }

    #[test]
    fn failure_leaves_no_target_and_no_temp_dir() {
        let base = std::env::temp_dir().join(format!("ossiframe-cli-write-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let fake_repo = base.join("repo"); // has no templates/starter
        fs::create_dir_all(&fake_repo).unwrap();
        let target = base.join("out/app");
        let tokens = Tokens::default();
        let src = git();
        let job = Job {
            repo_root: &fake_repo,
            target: &target,
            source: &src,
            modules: &[],
            tokens: &tokens,
            record: None,
        };
        assert!(generate(&job).is_err());
        assert!(!target.exists());
        let left: Vec<_> = fs::read_dir(base.join("out")).unwrap().collect();
        assert!(left.is_empty(), "temp dir left behind: {left:?}");
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn real_generation_in_git_mode_is_complete_and_standalone() {
        use crate::plan::{catalog, resolve_modules};
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let base = std::env::temp_dir().join(format!("ossiframe-cli-gen-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let src = git();
        let ids = [ossiframe_core::ModuleId::parse("linux-inventory").unwrap()];
        let modules = resolve_modules(&catalog(), &ids, true).unwrap();
        let tokens = render::starter_tokens(
            "Acme Ops",
            "dev.example.acme",
            "acme-ops",
            "acme_ops",
            &src,
            &modules,
            false,
        );
        let target = base.join("app");
        let job = Job {
            repo_root: &root,
            target: &target,
            source: &src,
            modules: &modules,
            tokens: &tokens,
            record: None,
        };
        generate(&job).unwrap();
        assert!(target.join("packages/ui/src/index.ts").is_file());
        assert!(!target.join("packages/ui/node_modules").exists());
        assert!(
            target
                .join("src/modules/linux-inventory/index.ts")
                .is_file()
        );
        assert!(target.join("src/modules/ports/index.ts").is_file());
        assert!(target.join("src-tauri/Cargo.toml").is_file());
        assert!(!target.join("src-tauri/Cargo.toml.tmpl").exists());
        assert!(target.join("modules/ports/src/lib.rs").is_file());
        assert!(!target.join("modules/ports/ui").exists());
        let lic = fs::read_to_string(target.join("OSSIFRAME-LICENSE")).unwrap();
        assert!(lic.contains("MIT License") && lic.contains("Copyright (c)"));
        for dir in [
            "packages/ui",
            "packages/client",
            "src/modules/linux-inventory",
            "src/modules/ports",
            "modules/ports",
        ] {
            assert!(lic.contains(&format!("- {dir}\n")), "missing {dir}");
        }
        // Generated CSP lines equal Doctor's.
        let csp = |p: &Path| -> Vec<String> {
            fs::read_to_string(p)
                .unwrap()
                .lines()
                .filter(|l| l.contains("\"csp\"") || l.contains("\"devCsp\""))
                .map(|l| l.trim().to_owned())
                .collect()
        };
        let doctor = csp(&root.join("apps/doctor/src-tauri/tauri.conf.json"));
        assert_eq!(doctor.len(), 2);
        assert_eq!(doctor, csp(&target.join("src-tauri/tauri.conf.json")));
        // Non-empty target is refused and nothing else is written next to it.
        assert!(generate(&job).is_err());
        assert_eq!(fs::read_dir(&base).unwrap().count(), 1);
        fs::remove_dir_all(&base).unwrap();
    }
}
