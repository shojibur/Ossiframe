//! Lists the private key files in the user's `~/.ssh` directory so the server form can offer them.
//!
//! The listing is read-only and returns names and paths only. It reads at most the first line of a
//! file (the key header) and never returns, logs or sends key contents. It never looks outside the
//! `.ssh` directory: a symlink is listed only when it resolves to a regular file inside it.

use serde::Serialize;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Largest file that is considered a key. Real private keys are a few KiB.
const MAX_KEY_BYTES: u64 = 16 * 1024;
/// Most entries returned.
const MAX_KEYS: usize = 50;
/// Bytes read from the start of a file to check the header.
const HEADER_BYTES: usize = 80;

/// One private key file found in `~/.ssh`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SshKeyDto {
    /// Path as the form stores it, for example `~/.ssh/id_ed25519`.
    pub path: String,
    /// File name, for example `id_ed25519`.
    pub name: String,
    /// `ed25519`, `rsa`, `ecdsa`, `dsa` or null when it cannot be told from the `.pub` file.
    pub kind: Option<String>,
}

/// Keys in `$HOME/.ssh`. An unreadable or missing directory gives an empty list.
pub fn list_ssh_keys() -> Vec<SshKeyDto> {
    let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) else {
        return Vec::new();
    };
    list_in(&PathBuf::from(home).join(".ssh"))
}

fn skipped_name(name: &str) -> bool {
    name.starts_with('.')
        || name.ends_with(".pub")
        || name.ends_with(".old")
        || name.ends_with(".bak")
        || name.starts_with("known_hosts")
        || name.starts_with("authorized_keys")
        || name.starts_with("config")
        || name.starts_with("environment")
}

fn is_private_key_header(file: &Path) -> bool {
    let mut buf = [0u8; HEADER_BYTES];
    let Ok(mut f) = File::open(file) else {
        return false;
    };
    let Ok(n) = f.read(&mut buf) else {
        return false;
    };
    let first = buf[..n].split(|b| *b == b'\n').next().unwrap_or(&[]);
    let Ok(line) = std::str::from_utf8(first) else {
        return false;
    };
    let line = line.trim();
    line.starts_with("-----BEGIN ") && line.ends_with("PRIVATE KEY-----")
}

fn kind_from_pub(dir: &Path, name: &str) -> Option<String> {
    let mut text = String::new();
    File::open(dir.join(format!("{name}.pub")))
        .ok()?
        .take(512)
        .read_to_string(&mut text)
        .ok()?;
    let word = text.split_whitespace().next()?;
    let kind = match word {
        "ssh-ed25519" | "sk-ssh-ed25519@openssh.com" => "ed25519",
        "ssh-rsa" => "rsa",
        "ssh-dss" => "dsa",
        w if w.starts_with("ecdsa-") || w.starts_with("sk-ecdsa-") => "ecdsa",
        _ => return None,
    };
    Some(kind.to_owned())
}

fn rank(name: &str) -> u8 {
    match name {
        "id_ed25519" => 0,
        "id_ecdsa" => 1,
        "id_rsa" => 2,
        _ => 3,
    }
}

/// The same listing for an explicit directory, so tests do not depend on the real home.
pub fn list_in(dir: &Path) -> Vec<SshKeyDto> {
    let Ok(root) = dir.canonicalize() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if skipped_name(&name) {
            continue;
        }
        // Resolve links and require the target to stay inside the directory.
        let Ok(real) = entry.path().canonicalize() else {
            continue;
        };
        if real.parent() != Some(root.as_path()) {
            continue;
        }
        let Ok(meta) = std::fs::metadata(&real) else {
            continue;
        };
        if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_KEY_BYTES {
            continue;
        }
        if !is_private_key_header(&real) {
            continue;
        }
        out.push(SshKeyDto {
            path: format!("~/.ssh/{name}"),
            kind: kind_from_pub(&root, &name),
            name,
        });
    }
    out.sort_by(|a, b| rank(&a.name).cmp(&rank(&b.name)).then(a.name.cmp(&b.name)));
    out.truncate(MAX_KEYS);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ossiframe-keys-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const KEY: &str =
        "-----BEGIN OPENSSH PRIVATE KEY-----\nAAAA\n-----END OPENSSH PRIVATE KEY-----\n";

    #[test]
    fn lists_private_keys_only_and_orders_them() {
        let d = temp_dir("list");
        std::fs::write(d.join("id_rsa"), KEY).unwrap();
        std::fs::write(d.join("id_ed25519"), KEY).unwrap();
        std::fs::write(d.join("id_ed25519.pub"), "ssh-ed25519 AAAA me@host\n").unwrap();
        std::fs::write(d.join("work_key"), "-----BEGIN RSA PRIVATE KEY-----\nx\n").unwrap();
        std::fs::write(d.join("known_hosts"), "host ssh-ed25519 AAAA\n").unwrap();
        std::fs::write(d.join("config"), "Host *\n").unwrap();
        std::fs::write(d.join("notes.txt"), "just text\n").unwrap();
        std::fs::write(d.join("binary"), [0xff, 0xfe, 0x00, 0x01]).unwrap();
        std::fs::write(d.join("public_only"), "-----BEGIN PUBLIC KEY-----\nx\n").unwrap();
        let keys = list_in(&d);
        let names: Vec<_> = keys.iter().map(|k| k.name.as_str()).collect();
        assert_eq!(names, ["id_ed25519", "id_rsa", "work_key"]);
        assert_eq!(keys[0].path, "~/.ssh/id_ed25519");
        assert_eq!(keys[0].kind.as_deref(), Some("ed25519"));
        assert_eq!(keys[1].kind, None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn skips_oversized_files_and_missing_directories() {
        let d = temp_dir("big");
        let mut big = KEY.to_owned();
        big.push_str(&"A".repeat(20 * 1024));
        std::fs::write(d.join("huge"), big).unwrap();
        assert!(list_in(&d).is_empty());
        assert!(list_in(&d.join("does-not-exist")).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_leaving_the_directory_is_not_listed() {
        let d = temp_dir("link");
        let outside = temp_dir("outside");
        std::fs::write(outside.join("secret"), KEY).unwrap();
        std::fs::write(d.join("real"), KEY).unwrap();
        std::os::unix::fs::symlink(outside.join("secret"), d.join("escape")).unwrap();
        std::os::unix::fs::symlink(d.join("real"), d.join("alias")).unwrap();
        let names: Vec<_> = list_in(&d).into_iter().map(|k| k.name).collect();
        // A link that stays inside the directory is listed; the one that leaves it is not.
        assert_eq!(names, ["alias", "real"]);
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[test]
    fn the_listing_never_contains_key_material() {
        let d = temp_dir("material");
        std::fs::write(d.join("id_ed25519"), KEY).unwrap();
        let json = serde_json::to_string(&list_in(&d)).unwrap();
        assert!(!json.contains("AAAA") && !json.contains("BEGIN"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
