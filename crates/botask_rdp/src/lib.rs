//! Headless RDP helpers for BotAsk: wrap a remote PowerShell command so the result
//! comes back through the clipboard channel with unique start/end markers and an exit code.
//!
//! The IronRDP session itself lives in the `botask-rdp` sidecar; this crate stays free of
//! network deps so unit tests can cover the wire format without a remote host.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// One shot id embedded in clipboard markers (never reused across commands).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkerId(String);

impl MarkerId {
    pub fn new() -> Self {
        Self(Uuid::new_v4().simple().to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn start_token(&self) -> String {
        format!("__BOTASK_RDP_START_{}__", self.0)
    }

    pub fn end_token(&self) -> String {
        format!("__BOTASK_RDP_END_{}__", self.0)
    }
}

impl Default for MarkerId {
    fn default() -> Self {
        Self::new()
    }
}

/// Build a PowerShell one-liner that runs `$Command`, then puts
/// `START\n<stdout+stderr>\nEXIT:<code>\nEND` on the clipboard.
pub fn wrap_command(command: &str, marker: &MarkerId) -> String {
    let start = marker.start_token();
    let end = marker.end_token();
    // Escape single quotes for PowerShell single-quoted string (double them).
    let cmd = command.replace('\'', "''");
    format!(
        "$ErrorActionPreference='Continue'; \
$__out = & {{ {cmd} }} 2>&1 | Out-String; \
$__code = if ($null -ne $LASTEXITCODE) {{ $LASTEXITCODE }} else {{ 0 }}; \
$__body = @'\n{start}\n'@ + $__out + @\"`nEXIT:$__code`n{end}`n\"@; \
Set-Clipboard -Value $__body"
    )
}

/// Parsed remote command result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandResult {
    pub stdout: String,
    pub exit_code: i32,
    pub marker: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    MissingStart,
    MissingEnd,
    MissingExit,
    BadExit,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingStart => write!(f, "ไม่พบ marker เริ่มต้นในคลิปบอร์ด"),
            Self::MissingEnd => write!(f, "ไม่พบ marker จบในคลิปบอร์ด"),
            Self::MissingExit => write!(f, "ไม่พบบรรทัด EXIT: ในผลลัพธ์"),
            Self::BadExit => write!(f, "รูปแบบ EXIT: ไม่ถูกต้อง"),
        }
    }
}

/// Extract the marked payload from clipboard text for this marker id.
pub fn parse_clipboard(text: &str, marker: &MarkerId) -> Result<CommandResult, ParseError> {
    let start = marker.start_token();
    let end = marker.end_token();
    let start_at = text.find(&start).ok_or(ParseError::MissingStart)?;
    let after_start = start_at + start.len();
    // skip optional newline after start token
    let body_start = if text[after_start..].starts_with('\r') {
        after_start + if text[after_start..].starts_with("\r\n") { 2 } else { 1 }
    } else if text[after_start..].starts_with('\n') {
        after_start + 1
    } else {
        after_start
    };
    let end_at = text[body_start..].find(&end).ok_or(ParseError::MissingEnd)? + body_start;
    let mid = &text[body_start..end_at];
    // last non-empty line before end should be EXIT:n
    let trimmed = mid.trim_end_matches(['\r', '\n']);
    let (stdout, exit_line) = match trimmed.rsplit_once('\n') {
        Some((rest, last)) => (rest.trim_end_matches('\r').to_string(), last.trim()),
        None => (String::new(), trimmed),
    };
    let code_str = exit_line.strip_prefix("EXIT:").ok_or(ParseError::MissingExit)?.trim();
    let exit_code: i32 = code_str.parse().map_err(|_| ParseError::BadExit)?;
    Ok(CommandResult { stdout, exit_code, marker: marker.as_str().to_string() })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    Disconnected,
    Connecting,
    Connected,
    Reconnecting,
}

/// What happened to the last command after a drop/reconnect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LastCommandFate {
    /// no command was in flight
    None,
    /// finished and we have a parsed result
    Succeeded,
    /// session dropped while waiting — do not auto-retry
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionStatus {
    pub state: SessionState,
    pub host: String,
    pub username: String,
    pub last_command_fate: LastCommandFate,
    pub detail: String,
}

impl SessionStatus {
    pub fn disconnected() -> Self {
        Self {
            state: SessionState::Disconnected,
            host: String::new(),
            username: String::new(),
            last_command_fate: LastCommandFate::None,
            detail: String::new(),
        }
    }
}

/// How long to wait for the clipboard marker before giving up (ms).
pub const DEFAULT_COMMAND_TIMEOUT_MS: u64 = 60_000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_clipboard_with_exit_zero() {
        let m = MarkerId::new();
        let clip = format!("{}\nhello\nworld\nEXIT:0\n{}\n", m.start_token(), m.end_token());
        let r = parse_clipboard(&clip, &m).unwrap();
        assert_eq!(r.stdout, "hello\nworld");
        assert_eq!(r.exit_code, 0);
        assert_eq!(r.marker, m.as_str());
    }

    #[test]
    fn roundtrip_nonzero_exit_and_noise_around() {
        let m = MarkerId::new();
        let clip = format!("junk before\n{}\nerr line\nEXIT:7\n{}\ntrailing", m.start_token(), m.end_token());
        let r = parse_clipboard(&clip, &m).unwrap();
        assert_eq!(r.stdout, "err line");
        assert_eq!(r.exit_code, 7);
    }

    #[test]
    fn wrong_marker_is_rejected() {
        let a = MarkerId::new();
        let b = MarkerId::new();
        let clip = format!("{}\nx\nEXIT:0\n{}\n", a.start_token(), a.end_token());
        assert_eq!(parse_clipboard(&clip, &b), Err(ParseError::MissingStart));
    }

    #[test]
    fn wrap_escapes_single_quotes() {
        let m = MarkerId::new();
        let s = wrap_command("Write-Output 'hi'", &m);
        assert!(s.contains("Write-Output ''hi''"));
        assert!(s.contains(&m.start_token()));
        assert!(s.contains("Set-Clipboard"));
    }

    #[test]
    fn markers_are_unique() {
        let a = MarkerId::new();
        let b = MarkerId::new();
        assert_ne!(a.as_str(), b.as_str());
    }
}
