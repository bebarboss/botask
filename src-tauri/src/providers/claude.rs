//! Claude Code in print mode (`claude -p --output-format stream-json`).

use super::cli::{find_binary, looks_like_cmd, ProviderKind};
use ask_core::{AppError, AppResult, CancellationToken};
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

pub struct ClaudeTurn {
    pub text: String,
}

pub async fn run_prompt(
    prompt: &str,
    model: Option<&str>,
    cwd: Option<&std::path::Path>,
    cancel: &CancellationToken,
    delta_tx: std::sync::mpsc::Sender<String>,
) -> AppResult<ClaudeTurn> {
    let bin = find_binary(ProviderKind::Claude).ok_or_else(|| {
        AppError::new("no_claude", "ไม่พบ claude CLI — ติดตั้ง Claude Code แล้วตั้ง PATH หรือเปิดใหม่")
    })?;
    let prompt = prompt.to_string();
    let model = model.map(str::to_string);
    let cwd = cwd.map(|p| p.to_path_buf());
    let cancel = cancel.clone();

    tokio::task::spawn_blocking(move || run_blocking(&bin.path, &prompt, model.as_deref(), cwd.as_deref(), &cancel, &delta_tx))
        .await
        .map_err(|e| AppError::new("claude", format!("thread: {e}")))?
}

fn run_blocking(
    path: &std::path::Path,
    prompt: &str,
    model: Option<&str>,
    cwd: Option<&std::path::Path>,
    cancel: &CancellationToken,
    delta_tx: &std::sync::mpsc::Sender<String>,
) -> AppResult<ClaudeTurn> {
    let mut cmd = if looks_like_cmd(path) {
        let mut c = Command::new("cmd.exe");
        let mut args = vec![
            "/C".into(),
            path.display().to_string(),
            "-p".into(),
            prompt.to_string(),
            "--output-format".into(),
            "stream-json".into(),
            "--verbose".into(),
        ];
        if let Some(m) = model.filter(|m| !m.is_empty()) {
            args.push("--model".into());
            args.push(m.to_string());
        }
        c.args(args);
        c
    } else {
        let mut c = Command::new(path);
        c.args(["-p", prompt, "--output-format", "stream-json", "--verbose"]);
        if let Some(m) = model.filter(|m| !m.is_empty()) {
            c.args(["--model", m]);
        }
        c
    };
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    let mut child = cmd.spawn().map_err(|e| AppError::new("claude", format!("เปิด claude ไม่ได้: {e}")))?;
    let stdout = child.stdout.take().ok_or_else(|| AppError::new("claude", "ไม่มี stdout"))?;
    let mut reader = BufReader::new(stdout);
    let mut text = String::new();
    let mut line = String::new();
    loop {
        if cancel.is_cancelled() {
            let _ = child.kill();
            return Err(AppError::cancelled());
        }
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(e) => {
                let _ = child.kill();
                return Err(AppError::new("claude", format!("อ่าน stream ไม่ได้: {e}")));
            }
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
            if let Some(chunk) = extract_delta(&v) {
                if !chunk.is_empty() {
                    let _ = delta_tx.send(chunk.clone());
                    text.push_str(&chunk);
                }
            }
        } else {
            // plain text fallback
            let _ = delta_tx.send(trimmed.to_string());
            text.push_str(trimmed);
            text.push('\n');
        }
    }
    let status = child.wait().map_err(|e| AppError::new("claude", format!("wait: {e}")))?;
    if !status.success() && text.trim().is_empty() {
        return Err(AppError::new("claude", format!("claude ออกด้วยรหัส {status}")));
    }
    if text.trim().is_empty() {
        return Err(AppError::new("claude_empty", "Claude Code ไม่ได้ตอบข้อความ"));
    }
    Ok(ClaudeTurn { text })
}

fn extract_delta(v: &Value) -> Option<String> {
    // stream-json variants used by Claude Code
    if v.get("type").and_then(|t| t.as_str()) == Some("assistant") {
        if let Some(content) = v.get("message").and_then(|m| m.get("content")).and_then(|c| c.as_array()) {
            let mut s = String::new();
            for part in content {
                if part.get("type").and_then(|t| t.as_str()) == Some("text") {
                    if let Some(t) = part.get("text").and_then(|t| t.as_str()) {
                        s.push_str(t);
                    }
                }
            }
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    if v.get("type").and_then(|t| t.as_str()) == Some("content_block_delta") {
        if let Some(t) = v.pointer("/delta/text").and_then(|t| t.as_str()) {
            return Some(t.to_string());
        }
    }
    if let Some(t) = v.get("text").and_then(|t| t.as_str()) {
        return Some(t.to_string());
    }
    None
}
