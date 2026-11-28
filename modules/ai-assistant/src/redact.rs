//! Redaction before anything leaves the machine.
//!
//! Address placeholders are exact-text replacement of the values the caller
//! supplies. Log masking is best effort: it catches common patterns, not every
//! secret. The user can always see exactly what was sent.
use serde_json::Value;
const ADDRESS: &str = "<server-address>";
const HOSTNAME: &str = "<hostname>";
const MASK: &str = "<masked>";
const KEY_REMOVED: &str = "<private key removed>";
/// Lines containing one of these (case-insensitive) are dropped.
const DROP_LINES: [&str; 5] = [
    "authorization:",
    "proxy-authorization:",
    "cookie:",
    "set-cookie:",
    "x-api-key:",
];
const SECRET_KEYS: [&str; 6] = ["password", "passwd", "token", "secret", "api_key", "apikey"];
#[derive(Debug, Clone, Default)]
pub struct Redactor {
    /// Connection address (host or IP the user typed).
    pub host: Option<String>,
    pub hostname: Option<String>,
    pub ips: Vec<String>,
    /// Address replacement on or off. Log masking always runs.
    pub enabled: bool,
}
impl Redactor {
    /// Log masking, then address placeholders when enabled.
    pub fn redact(&self, text: &str) -> String {
        let masked = mask_logs(text);
        if self.enabled {
            self.replace_addresses(&masked)
        } else {
            masked
        }
    }
    /// Applies [`Redactor::redact`] to every string in a JSON value (keys untouched).
    pub fn redact_value(&self, value: &Value) -> Value {
        match value {
            Value::String(s) => Value::String(self.redact(s)),
            Value::Array(a) => Value::Array(a.iter().map(|v| self.redact_value(v)).collect()),
            Value::Object(o) => Value::Object(
                o.iter()
                    .map(|(k, v)| {
                        // `"password": "x"` is masked by key, not only by text.
                        if is_secret_key(k) && v.is_string() {
                            (k.clone(), Value::String(MASK.to_owned()))
                        } else {
                            (k.clone(), self.redact_value(v))
                        }
                    })
                    .collect(),
            ),
            other => other.clone(),
        }
    }
    fn replace_addresses(&self, text: &str) -> String {
        let mut pairs: Vec<(&str, &str)> = Vec::new();
        for v in self.host.iter().chain(self.ips.iter()) {
            pairs.push((v, ADDRESS));
        }
        if let Some(h) = &self.hostname {
            pairs.push((h, HOSTNAME));
        }
        pairs.retain(|(v, _)| !v.trim().is_empty());
        pairs.sort_by_key(|(v, _)| std::cmp::Reverse(v.len()));
        let mut out = text.to_owned();
        for (needle, with) in pairs {
            out = replace_bounded(&out, needle.trim(), with);
        }
        out
    }
}
fn is_secret_key(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    SECRET_KEYS.iter().any(|s| k == *s)
}
fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}
/// ASCII case-insensitive replacement of whole tokens.
fn replace_bounded(text: &str, needle: &str, with: &str) -> String {
    let (hay, pat) = (text.to_ascii_lowercase(), needle.to_ascii_lowercase());
    let bytes = hay.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    let mut from = 0;
    while let Some(rel) = hay[from..].find(&pat) {
        let start = from + rel;
        let end = start + pat.len();
        let before_ok = start == 0 || !is_word(bytes[start - 1]);
        let after_ok = end >= bytes.len() || !is_word(bytes[end]);
        if before_ok && after_ok {
            out.push_str(&text[last..start]);
            out.push_str(with);
            last = end;
        }
        from = end;
    }
    out.push_str(&text[last..]);
    out
}
/// Best-effort secret masking for log text. Always applied.
///
/// - Drops whole lines containing an authentication header.
/// - Replaces private key blocks.
/// - Masks values after `password`, `passwd`, `token`, `secret`, `api_key`,
///   `apikey` followed by `=` or `:` (plain, quoted or JSON).
pub fn mask_logs(text: &str) -> String {
    let text = remove_private_keys(text);
    let mut out = Vec::new();
    for line in text.split('\n') {
        let lower = line.to_ascii_lowercase();
        if DROP_LINES.iter().any(|h| lower.contains(h)) {
            continue;
        }
        out.push(mask_line(line, &lower));
    }
    out.join("\n")
}
fn remove_private_keys(text: &str) -> String {
    const BEGIN: &str = "-----BEGIN ";
    const TAIL: &str = "PRIVATE KEY-----";
    const END: &str = "-----END ";
    let mut out = String::new();
    let mut rest = text;
    while let Some(b) = rest.find(BEGIN) {
        let after = &rest[b + BEGIN.len()..];
        let Some(t) = after.find(TAIL) else { break };
        // The label between BEGIN and PRIVATE KEY must be short and on one line.
        if after[..t].contains('\n') || t > 40 {
            out.push_str(&rest[..b + BEGIN.len()]);
            rest = after;
            continue;
        }
        out.push_str(&rest[..b]);
        out.push_str(KEY_REMOVED);
        let body = &after[t + TAIL.len()..];
        rest = match body.find(END).map(|e| (e, &body[e + END.len()..])) {
            Some((_, tail)) => match tail.find(TAIL) {
                Some(i) => &tail[i + TAIL.len()..],
                None => "",
            },
            None => "",
        };
    }
    out.push_str(rest);
    out
}
fn mask_line(line: &str, lower: &str) -> String {
    let b = lower.as_bytes();
    let mut out = String::new();
    let mut last = 0;
    let mut i = 0;
    while i < b.len() {
        let Some(key) = SECRET_KEYS.iter().find(|k| lower[i..].starts_with(**k)) else {
            i += 1;
            continue;
        };
        let mut q = i + key.len();
        if q < b.len() && (b[q] == b'"' || b[q] == b'\'') {
            q += 1;
        }
        while q < b.len() && b[q] == b' ' {
            q += 1;
        }
        if q >= b.len() || (b[q] != b'=' && b[q] != b':') {
            i += key.len();
            continue;
        }
        q += 1;
        while q < b.len() && b[q] == b' ' {
            q += 1;
        }
        let (start, end) = if q < b.len() && (b[q] == b'"' || b[q] == b'\'') {
            let quote = b[q];
            let s = q + 1;
            let e = b[s..]
                .iter()
                .position(|c| *c == quote)
                .map_or(b.len(), |p| s + p);
            (s, e)
        } else {
            let e = b[q..]
                .iter()
                .position(|c| b" \t,&;\"')}".contains(c))
                .map_or(b.len(), |p| q + p);
            (q, e)
        };
        if end == start {
            i = q.max(i + 1);
            continue;
        }
        out.push_str(&line[last..start]);
        out.push_str(MASK);
        last = end;
        i = end;
    }
    out.push_str(&line[last..]);
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    fn on() -> Redactor {
        Redactor {
            host: Some("203.0.113.9".into()),
            hostname: Some("web-01".into()),
            ips: vec!["10.0.0.5".into()],
            enabled: true,
        }
    }
    #[test]
    fn replaces_address_hostname_and_ips() {
        let t = on().redact("host Web-01 at 203.0.113.9 and 10.0.0.5, not 10.0.0.55");
        assert_eq!(
            t,
            "host <hostname> at <server-address> and <server-address>, not 10.0.0.55"
        );
    }
    #[test]
    fn disabled_keeps_addresses_but_still_masks() {
        let r = Redactor {
            enabled: false,
            ..on()
        };
        let t = r.redact("203.0.113.9 password=abc");
        assert_eq!(t, "203.0.113.9 password=<masked>");
    }
    #[test]
    fn drops_auth_header_lines() {
        let t = mask_logs(
            "ok\nAuthorization: Bearer abc\nx-API-key: k\nCookie: a=b\nSet-Cookie: s\nProxy-Authorization: x\nend",
        );
        assert_eq!(t, "ok\nend");
    }
    #[test]
    fn masks_secret_values() {
        let t = mask_logs(
            "db password=hunter2 next token: abc123, \"secret\":\"s3\", api_key='k k' apikey=z&a=1 tokens=5",
        );
        assert!(!t.contains("hunter2") && !t.contains("abc123"));
        assert!(!t.contains("s3") && !t.contains("k k") && !t.contains("=z"));
        assert!(t.contains("a=1"), "{t}");
        assert!(t.contains("tokens=5"), "{t}");
    }
    #[test]
    fn removes_private_key_blocks() {
        let t = mask_logs(
            "before\n-----BEGIN OPENSSH PRIVATE KEY-----\nAAAA\nBBBB\n-----END OPENSSH PRIVATE KEY-----\nafter",
        );
        assert_eq!(t, "before\n<private key removed>\nafter");
        let open = mask_logs("x\n-----BEGIN RSA PRIVATE KEY-----\nAAAA");
        assert_eq!(open, "x\n<private key removed>");
    }
    #[test]
    fn redacts_json_values_and_secret_keys() {
        let v = serde_json::json!({"a": ["web-01"], "password": "p", "n": 1});
        let r = on().redact_value(&v);
        assert_eq!(
            r,
            serde_json::json!({"a": ["<hostname>"], "password": "<masked>", "n": 1})
        );
    }
}
