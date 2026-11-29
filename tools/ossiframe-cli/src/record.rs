//! The project record `ossiframe.json`, path safety and hashing.
//!
//! The record holds the inputs of a generated project (no secrets): what
//! `add`, `remove` and `new-module` need to render it again. Every path the
//! CLI reads or writes in a project goes through [`safe_path`], which keeps
//! it inside the project and refuses symlink components.
use crate::plan::{self, LocalModule, OssiframeSource};
use crate::validate::{AppIdentifier, ProductName};
use ossiframe_core::ModuleId;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
pub const RECORD_FILE: &str = "ossiframe.json";
/// Schema of new records. Schema 2 adds `optIns.appDeploy`; schema 1 records
/// are read and stay schema 1 unless application deployment is added.
pub const SCHEMA: u32 = 2;
fn is_false(b: &bool) -> bool {
    !*b
}
/// Files whose content depends on the module selection.
pub const MANAGED_FILES: &[&str] = &[
    "package.json",
    "src-tauri/Cargo.toml",
    "src-tauri/src/lib.rs",
    "src-tauri/build.rs",
    "src-tauri/capabilities/main.json",
    "src/App.tsx",
    "src/modules.ts",
    "OSSIFRAME-LICENSE",
];
/// Managed files that declare what the app may do. A merged copy is
/// accepted only if its declarations equal the generator's.
pub const SECURITY_FILES: &[&str] = &[
    "src-tauri/Cargo.toml",
    "src-tauri/src/lib.rs",
    "src-tauri/build.rs",
    "src-tauri/capabilities/main.json",
];
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RecordError {
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Path(String),
    #[error("{path}: {message}")]
    Io { path: String, message: String },
}
fn invalid<T>(m: impl Into<String>) -> Result<T, RecordError> {
    Err(RecordError::Invalid(m.into()))
}
pub fn io_err(p: &Path, e: std::io::Error) -> RecordError {
    RecordError::Io {
        path: p.display().to_string(),
        message: e.kind().to_string(),
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum SourceRecord {
    Git { rev: String },
    Local { path: String },
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OptIns {
    pub provisioning: bool,
    pub terminal: bool,
    pub files: bool,
    pub file_write: bool,
    pub tunnels: bool,
    /// Schema 2. Omitted when false, so schema 1 records stay schema 1.
    #[serde(default, skip_serializing_if = "is_false")]
    pub app_deploy: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LocalModuleRecord {
    pub id: String,
    #[serde(rename = "crate")]
    pub crate_name: String,
    #[serde(rename = "type")]
    pub type_path: String,
    pub ui: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Record {
    pub schema: u32,
    pub generator: String,
    pub name: String,
    pub identifier: String,
    pub source: SourceRecord,
    /// Explicitly selected catalog modules (dependencies are resolved again).
    pub modules: Vec<String>,
    /// The `ports` example is registered. Its copied source is developer-owned.
    pub example_module: bool,
    pub local_modules: Vec<LocalModuleRecord>,
    pub opt_ins: OptIns,
    /// SHA-256 of each managed file and module folder as last written or
    /// accepted by the CLI. Folders end with `/`.
    pub managed: BTreeMap<String, String>,
}
/// A record checked against the catalog, ready for rendering.
#[derive(Debug, Clone)]
pub struct Checked {
    pub name: ProductName,
    pub identifier: AppIdentifier,
    pub modules: Vec<ModuleId>,
    pub local: Vec<LocalModule>,
    pub source: OssiframeSource,
}
fn is_crate_name(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}
fn is_type_path(s: &str) -> bool {
    let Some((lib, ty)) = s.split_once("::") else {
        return false;
    };
    !lib.is_empty()
        && lib.starts_with(|c: char| c.is_ascii_lowercase())
        && lib
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && ty.starts_with(|c: char| c.is_ascii_uppercase())
        && ty.chars().all(|c| c.is_ascii_alphanumeric())
        && ty.len() <= 64
}
/// A managed path the record may name: a fixed file, or the UI folder of a
/// catalog module.
pub fn is_managed_path(p: &str) -> bool {
    if MANAGED_FILES.contains(&p) {
        return true;
    }
    p.strip_prefix("src/modules/")
        .and_then(|rest| rest.strip_suffix('/'))
        .is_some_and(|id| {
            plan::catalog()
                .iter()
                .any(|e| e.manifest.id.as_str() == id && !e.is_example)
        })
}
impl Record {
    /// Validates every field. Name and identifier use the generator's own
    /// parsers; the `dev.ossiframe.*` namespace check applies to `new` only.
    pub fn check(&self) -> Result<Checked, RecordError> {
        if !(1..=SCHEMA).contains(&self.schema) {
            return invalid(format!("unsupported record schema {}", self.schema));
        }
        if self.schema < 2 && self.opt_ins.app_deploy {
            return invalid("appDeploy needs record schema 2");
        }
        let name =
            ProductName::parse(&self.name).map_err(|e| RecordError::Invalid(e.to_string()))?;
        let identifier = AppIdentifier::parse(&self.identifier, true)
            .map_err(|e| RecordError::Invalid(e.to_string()))?;
        let cat = plan::catalog();
        let mut modules = Vec::new();
        for m in &self.modules {
            let id = ModuleId::parse(m).map_err(|e| RecordError::Invalid(e.to_string()))?;
            if !cat.iter().any(|e| e.manifest.id == id && !e.is_example) {
                return invalid(format!("unknown module '{m}' in the record"));
            }
            if modules.contains(&id) {
                return invalid(format!("module '{m}' is listed twice"));
            }
            modules.push(id);
        }
        let mut local = Vec::new();
        for l in &self.local_modules {
            let id = ModuleId::parse(&l.id).map_err(|e| RecordError::Invalid(e.to_string()))?;
            if cat.iter().any(|e| e.manifest.id == id)
                || local.iter().any(|m: &LocalModule| m.id == id)
            {
                return invalid(format!("local module id '{}' is not unique", l.id));
            }
            if !is_crate_name(&l.crate_name) || !is_type_path(&l.type_path) {
                return invalid(format!(
                    "local module '{}' has an invalid crate or type name",
                    l.id
                ));
            }
            local.push(LocalModule {
                id,
                crate_name: l.crate_name.clone(),
                type_path: l.type_path.clone(),
                ui: l.ui,
            });
        }
        let source = match &self.source {
            SourceRecord::Git { rev } => {
                crate::validate::parse_rev(rev).map_err(|e| RecordError::Invalid(e.to_string()))?;
                OssiframeSource::Git { rev: rev.clone() }
            }
            SourceRecord::Local { path } => {
                let p = Path::new(path);
                if !p.is_absolute() || path.chars().any(char::is_control) {
                    return invalid("local source path must be absolute");
                }
                OssiframeSource::Local {
                    root: p.to_path_buf(),
                }
            }
        };
        if self.opt_ins.file_write && !self.opt_ins.files {
            return invalid("fileWrite needs files");
        }
        for (k, v) in &self.managed {
            if !is_managed_path(k) {
                return invalid(format!("'{k}' is not a managed path"));
            }
            if v.len() != 64 || !v.chars().all(|c| c.is_ascii_hexdigit()) {
                return invalid(format!("'{k}' has an invalid hash"));
            }
        }
        Ok(Checked {
            name,
            identifier,
            modules,
            local,
            source,
        })
    }
    pub fn to_json(&self) -> String {
        let mut s = serde_json::to_string_pretty(self).expect("record serializes");
        s.push('\n');
        s
    }
}
/// Reads and validates `ossiframe.json`. The file must be a regular file,
/// not a symlink, and at most 1 MiB.
pub fn read(project: &Path) -> Result<(Record, Checked), RecordError> {
    let path = safe_path(project, RECORD_FILE)?;
    let meta = fs::symlink_metadata(&path).map_err(|_| {
        RecordError::Invalid(format!(
            "no {RECORD_FILE} in {}: this project was not generated by this CLI version (regenerate it, or change modules by hand)",
            project.display()
        ))
    })?;
    if !meta.is_file() || meta.len() > 1024 * 1024 {
        return invalid(format!(
            "{RECORD_FILE} must be a regular file of at most 1 MiB"
        ));
    }
    let text = fs::read_to_string(&path).map_err(|e| io_err(&path, e))?;
    let rec: Record = serde_json::from_str(&text)
        .map_err(|e| RecordError::Invalid(format!("{RECORD_FILE}: {e}")))?;
    let checked = rec.check()?;
    Ok((rec, checked))
}
/// `root/rel`, refusing absolute paths, `..`, and any existing symlink
/// component (including `root` itself).
pub fn safe_path(root: &Path, rel: &str) -> Result<PathBuf, RecordError> {
    let bad = |m: &str| RecordError::Path(format!("{rel}: {m}"));
    if rel.is_empty() || rel.contains('\0') {
        return Err(bad("empty or invalid path"));
    }
    let rel_path = Path::new(rel.trim_end_matches('/'));
    let mut out = root.to_path_buf();
    if fs::symlink_metadata(root).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(bad("the project directory is a symlink"));
    }
    for c in rel_path.components() {
        match c {
            Component::Normal(part) => {
                out.push(part);
                if fs::symlink_metadata(&out).is_ok_and(|m| m.file_type().is_symlink()) {
                    return Err(bad("path goes through a symlink"));
                }
            }
            _ => return Err(bad("must be a plain relative path inside the project")),
        }
    }
    Ok(out)
}
pub fn sha_bytes(b: &[u8]) -> String {
    let d = Sha256::digest(b);
    d.iter().map(|x| format!("{x:02x}")).collect()
}
/// Hash of a file, or `None` if it does not exist. Refuses symlinks.
pub fn hash_file(p: &Path) -> Result<Option<String>, RecordError> {
    match fs::symlink_metadata(p) {
        Err(_) => Ok(None),
        Ok(m) if m.file_type().is_symlink() => {
            Err(RecordError::Path(format!("{} is a symlink", p.display())))
        }
        Ok(m) if !m.is_file() => Err(RecordError::Path(format!("{} is not a file", p.display()))),
        Ok(_) => Ok(Some(sha_bytes(&fs::read(p).map_err(|e| io_err(p, e))?))),
    }
}
/// Hash of a folder's tree (relative paths and file hashes, sorted), or
/// `None` if it does not exist. Refuses symlinks anywhere inside.
pub fn hash_tree(p: &Path) -> Result<Option<String>, RecordError> {
    match fs::symlink_metadata(p) {
        Err(_) => return Ok(None),
        Ok(m) if m.file_type().is_symlink() => {
            return Err(RecordError::Path(format!("{} is a symlink", p.display())));
        }
        Ok(m) if !m.is_dir() => {
            return Err(RecordError::Path(format!(
                "{} is not a folder",
                p.display()
            )));
        }
        Ok(_) => {}
    }
    let mut entries = Vec::new();
    collect(p, p, &mut entries)?;
    entries.sort();
    let mut h = Sha256::new();
    for (rel, sha) in entries {
        h.update(rel.as_bytes());
        h.update([0]);
        h.update(sha.as_bytes());
        h.update(b"\n");
    }
    Ok(Some(
        h.finalize().iter().map(|x| format!("{x:02x}")).collect(),
    ))
}
fn collect(base: &Path, dir: &Path, out: &mut Vec<(String, String)>) -> Result<(), RecordError> {
    for e in fs::read_dir(dir).map_err(|e| io_err(dir, e))? {
        let e = e.map_err(|e| io_err(dir, e))?;
        let p = e.path();
        let ft = e.file_type().map_err(|e| io_err(&p, e))?;
        let rel = p
            .strip_prefix(base)
            .unwrap_or(&p)
            .to_string_lossy()
            .into_owned();
        if ft.is_symlink() {
            return Err(RecordError::Path(format!("{} is a symlink", p.display())));
        } else if ft.is_dir() {
            collect(base, &p, out)?;
        } else {
            out.push((rel, sha_bytes(&fs::read(&p).map_err(|e| io_err(&p, e))?)));
        }
    }
    Ok(())
}
/// Hash of a managed path (folder paths end with `/`).
pub fn hash_managed(root: &Path, rel: &str) -> Result<Option<String>, RecordError> {
    let p = safe_path(root, rel)?;
    if rel.ends_with('/') {
        hash_tree(&p)
    } else {
        hash_file(&p)
    }
}
/// Managed paths present in a rendered app: the fixed files and the copied
/// catalog module UI folders.
pub fn managed_paths(rendered: &Path) -> Result<Vec<String>, RecordError> {
    let mut out: Vec<String> = MANAGED_FILES
        .iter()
        .filter(|f| rendered.join(f).is_file())
        .map(|f| (*f).to_owned())
        .collect();
    for e in plan::catalog()
        .iter()
        .filter(|e| !e.is_example && e.ui_dir.is_some())
    {
        let rel = format!("src/modules/{}/", e.manifest.id);
        if rendered.join(&rel).is_dir() {
            out.push(rel);
        }
    }
    Ok(out)
}
/// The managed hashes of a rendered app.
pub fn managed_hashes(rendered: &Path) -> Result<BTreeMap<String, String>, RecordError> {
    let mut out = BTreeMap::new();
    for rel in managed_paths(rendered)? {
        if let Some(h) = hash_managed(rendered, &rel)? {
            out.insert(rel, h);
        }
    }
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn rec() -> Record {
        Record {
            schema: 1,
            generator: "0.1.0".into(),
            name: "Acme Ops".into(),
            identifier: "dev.example.acme".into(),
            source: SourceRecord::Git {
                rev: "a".repeat(40),
            },
            modules: vec!["linux-monitoring".into()],
            example_module: false,
            local_modules: vec![LocalModuleRecord {
                id: "acme-disk".into(),
                crate_name: "acme-disk".into(),
                type_path: "acme_disk::AcmeDisk".into(),
                ui: true,
            }],
            opt_ins: OptIns::default(),
            managed: BTreeMap::from([("src/modules.ts".into(), "0".repeat(64))]),
        }
    }
    #[test]
    fn records_round_trip_and_validate() {
        let r = rec();
        let back: Record = serde_json::from_str(&r.to_json()).unwrap();
        assert_eq!(back, r);
        assert!(r.check().is_ok());
    }
    #[test]
    fn schema_1_records_are_read_and_written_without_new_fields() {
        let mut r = rec();
        r.schema = 1;
        let json = r.to_json();
        assert!(!json.contains("appDeploy"), "{json}");
        let back: Record = serde_json::from_str(&json).unwrap();
        assert_eq!(back.schema, 1);
        assert!(back.check().is_ok());
        let mut r2 = rec();
        r2.opt_ins.app_deploy = true;
        assert!(r2.to_json().contains("\"appDeploy\": true"));
    }
    #[test]
    fn hostile_records_are_refused() {
        let mut bad = vec![];
        let mut r = rec();
        r.schema = 3;
        bad.push(r);
        let mut r = rec();
        r.schema = 1;
        r.opt_ins.app_deploy = true;
        bad.push(r);
        let mut r = rec();
        r.modules = vec!["no-such".into()];
        bad.push(r);
        let mut r = rec();
        r.modules = vec!["ports".into()];
        bad.push(r);
        let mut r = rec();
        r.local_modules[0].id = "linux-logs".into();
        bad.push(r);
        let mut r = rec();
        r.local_modules[0].type_path = "x::y; evil".into();
        bad.push(r);
        let mut r = rec();
        r.local_modules[0].crate_name = "../x".into();
        bad.push(r);
        let mut r = rec();
        r.source = SourceRecord::Git { rev: "HEAD".into() };
        bad.push(r);
        let mut r = rec();
        r.source = SourceRecord::Local {
            path: "relative".into(),
        };
        bad.push(r);
        for k in [
            "../outside",
            "/etc/passwd",
            "src/main.rs",
            "src/modules/acme-disk/",
            "src/modules/ports/",
        ] {
            let mut r = rec();
            r.managed = BTreeMap::from([(k.into(), "0".repeat(64))]);
            bad.push(r);
        }
        let mut r = rec();
        r.opt_ins.file_write = true;
        bad.push(r);
        for r in bad {
            assert!(r.check().is_err(), "{r:?}");
        }
        assert!(
            serde_json::from_str::<Record>(
                &rec()
                    .to_json()
                    .replace("\"schema\"", "\"extra\": 1, \"schema\"")
            )
            .is_err()
        );
    }
    // Uses Unix symlinks; Windows symlinks need extra privileges.
    #[cfg(unix)]
    #[test]
    fn paths_stay_inside_and_refuse_symlinks() {
        let d = std::env::temp_dir().join(format!("ossiframe-cli-rec-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("src")).unwrap();
        for bad in ["../x", "/abs", "a/../../x", ""] {
            assert!(safe_path(&d, bad).is_err(), "{bad}");
        }
        assert!(safe_path(&d, "src/modules.ts").is_ok());
        let outside =
            std::env::temp_dir().join(format!("ossiframe-cli-out-{}", std::process::id()));
        fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, d.join("src-tauri")).unwrap();
        assert!(safe_path(&d, "src-tauri/src/lib.rs").is_err());
        std::os::unix::fs::symlink(&outside, d.join("src/modules")).unwrap();
        assert!(hash_managed(&d, "src/modules/linux-monitoring/").is_err());
        fs::create_dir_all(d.join("tree")).unwrap();
        fs::write(d.join("tree/a"), "1").unwrap();
        let h1 = hash_tree(&d.join("tree")).unwrap().unwrap();
        fs::write(d.join("tree/a"), "2").unwrap();
        assert_ne!(h1, hash_tree(&d.join("tree")).unwrap().unwrap());
        std::os::unix::fs::symlink("/etc", d.join("tree/link")).unwrap();
        assert!(hash_tree(&d.join("tree")).is_err());
        let _ = fs::remove_dir_all(&d);
        let _ = fs::remove_dir_all(&outside);
    }
}
