//! Keep secrets out of messages, logs and the UI.

use once_cell::sync::Lazy;
use regex::Regex;

static SK: Lazy<Regex> = Lazy::new(|| Regex::new(r"sk-[A-Za-z0-9_\-]{6,}").unwrap());
static BEARER: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)bearer\s+[A-Za-z0-9_\-\.]{8,}").unwrap());

/// Last 4 characters only — the one piece of a key the UI may show.
pub fn last4(key: &str) -> String {
    let chars: Vec<char> = key.trim().chars().collect();
    let n = chars.len();
    chars[n.saturating_sub(4)..].iter().collect()
}

/// Remove the given key and anything that looks like a key / bearer token.
pub fn redact_secret(text: &str, key: Option<&str>) -> String {
    let mut out = text.to_string();
    if let Some(k) = key.map(str::trim).filter(|k| k.len() >= 6) {
        out = out.replace(k, "sk-••••");
    }
    let out = SK.replace_all(&out, "sk-••••");
    BEARER.replace_all(&out, "Bearer ••••").into_owned()
}
