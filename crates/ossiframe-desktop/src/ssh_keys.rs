//! Lists the private key files in the user's `~/.ssh` directory so the server form can offer them.
//!
//! The listing is read-only and returns names and paths only. It reads at most the first line of a
//! file (the key header) and never returns, logs or sends key contents. It never looks outside the
//! `.ssh` directory: a symlink is listed only when it resolves to a regular file inside it.
//!
//! Privacy and bounds, checked by the tests below:
//! - Output is `~/.ssh/<name>`, the name and a key type word. No absolute path (no user name), no
//!   comment from a `.pub` file, no file content, and no error text. Failures give an empty list.
//! - Work is bounded: at most `MAX_SCANNED` entries, 16 KiB per file, an 80 byte read of a private
//!   candidate and a 512 byte read of its `.pub`, and `MAX_KEYS` results.
//! - Only regular files are opened. A named pipe or device is skipped by the `stat` check first. (A
//!   file swapped for a pipe between the check and the open would need write access to `~/.ssh`,
//!   which already means the account is compromised.)

use serde::Serialize;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Largest file that is considered a key. Real private keys are a few KiB.
const MAX_KEY_BYTES: u64 = 16 * 1024;
/// Most entries returned.
const MAX_KEYS: usize = 50;
/// Most directory entries examined. A normal `~/.ssh` has a handful; this bounds the work (one
/// `canonicalize`, one `stat` and at most one 80 byte read per entry) when the directory is huge.
const MAX_SCANNED: usize = 512;
/// Names that are always checked, so the usual keys are found even in a directory over the cap.
const WELL_KNOWN: [&str; 4] = ["id_ed25519", "id_ecdsa", "id_rsa", "id_dsa"];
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
    let pub_path = dir.join(format!("{name}.pub"));
    // Same rules as for keys: a regular, small file that stays inside the directory.
    let real = pub_path.canonicalize().ok()?;
    if real.parent() != Some(dir) {
        return None;
    }
    let meta = std::fs::metadata(&real).ok()?;
    if !meta.is_file() || meta.len() > MAX_KEY_BYTES {
        return None;
    }
    let mut text = String::new();
    File::open(real)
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
    list_in_limited(dir, MAX_SCANNED)
}

fn list_in_limited(dir: &Path, max_scanned: usize) -> Vec<SshKeyDto> {
    let Ok(root) = dir.canonicalize() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .take(max_scanned)
        .filter_map(|e| e.file_name().to_str().map(str::to_owned))
        .collect();
    for known in WELL_KNOWN {
        if !names.iter().any(|n| n == known) && root.join(known).exists() {
            names.push(known.to_owned());
        }
    }
    let mut out = Vec::new();
    for name in names {
        if skipped_name(&name) {
            continue;
        }
        // Resolve links and require the target to stay inside the directory.
        let Ok(real) = root.join(&name).canonicalize() else {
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

    #[test]
    fn output_is_names_only_and_never_leaks_paths_comments_or_content() {
        let d = temp_dir("leak");
        std::fs::write(d.join("id_ed25519"), KEY).unwrap();
        std::fs::write(
            d.join("id_ed25519.pub"),
            "ssh-ed25519 AAAAC3Nza secret-comment-me@private-host\n",
        )
        .unwrap();
        let keys = list_in(&d);
        let json = serde_json::to_string(&keys).unwrap();
        assert_eq!(
            json,
            r#"[{"path":"~/.ssh/id_ed25519","name":"id_ed25519","kind":"ed25519"}]"#
        );
        let home = std::env::temp_dir().to_string_lossy().into_owned();
        assert!(!json.contains(&home) && !json.contains("secret-comment"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_header_alone_is_not_enough_and_long_lines_are_not_read_whole() {
        let d = temp_dir("header");
        // A first line that is far longer than the 80 byte read and never ends: not a header.
        std::fs::write(
            d.join("longline"),
            "-----BEGIN ".to_owned() + &"x".repeat(10_000),
        )
        .unwrap();
        // A real header followed by anything is accepted from the first line only.
        std::fs::write(
            d.join("real"),
            "-----BEGIN RSA PRIVATE KEY-----\n\u{0}\u{1}garbage",
        )
        .unwrap();
        let names: Vec<_> = list_in(&d).into_iter().map(|k| k.name).collect();
        assert_eq!(names, ["real"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn work_is_bounded_but_the_usual_keys_are_always_found() {
        let d = temp_dir("bounded");
        for i in 0..40 {
            std::fs::write(d.join(format!("k{i:03}")), KEY).unwrap();
        }
        std::fs::write(d.join("id_ed25519"), KEY).unwrap();
        // Scanning only 5 entries: the cap is honoured, yet id_ed25519 is still probed by name.
        let few = list_in_limited(&d, 5);
        assert!(few.len() <= 6, "{}", few.len());
        assert_eq!(few[0].name, "id_ed25519");
        // The result list is capped too.
        for i in 40..80 {
            std::fs::write(d.join(format!("k{i:03}")), KEY).unwrap();
        }
        assert_eq!(list_in(&d).len(), MAX_KEYS);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn a_pub_link_to_another_file_gives_no_kind() {
        let d = temp_dir("publink");
        let outside = temp_dir("pubout");
        std::fs::write(outside.join("other.pub"), "ssh-ed25519 AAAA x\n").unwrap();
        std::fs::write(d.join("id_rsa"), KEY).unwrap();
        std::os::unix::fs::symlink(outside.join("other.pub"), d.join("id_rsa.pub")).unwrap();
        assert_eq!(list_in(&d)[0].kind, None);
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&outside);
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
