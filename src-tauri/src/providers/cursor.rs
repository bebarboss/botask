//! Cursor Agent over ACP (`cursor-agent acp`) — NDJSON JSON-RPC on stdio.

use super::cli::{find_binary, looks_like_cmd, ProviderKind};
use ask_core::{AppError, AppResult, CancellationToken};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub struct CursorTurn {
    pub text: String,
}

/// Run one ACP prompt and collect assistant text. Streams deltas on `delta_tx`.
pub async fn run_prompt(
    prompt: &str,
    model: Option<&str>,
    cwd: Option<&std::path::Path>,
    cancel: &CancellationToken,
    delta_tx: std::sync::mpsc::Sender<String>,
) -> AppResult<CursorTurn> {
    let bin = find_binary(ProviderKind::Cursor).ok_or_else(|| {
        AppError::new("no_cursor", "ไม่พบ cursor-agent — ติดตั้ง Cursor CLI แล้วตั้ง PATH หรือเปิดใหม่")
    })?;
    let prompt = prompt.to_string();
    let model = model.map(str::to_string);
    let cwd = cwd.map(|p| p.to_path_buf());
    let cancel = cancel.clone();

    tokio::task::spawn_blocking(move || run_blocking(&bin.path, &prompt, model.as_deref(), cwd.as_deref(), &cancel, &delta_tx))
        .await
        .map_err(|e| AppError::new("cursor", format!("thread: {e}")))?
}

fn run_blocking(
    path: &std::path::Path,
    prompt: &str,
    model: Option<&str>,
    cwd: Option<&std::path::Path>,
    cancel: &CancellationToken,
    delta_tx: &std::sync::mpsc::Sender<String>,
) -> AppResult<CursorTurn> {
    let mut cmd = if looks_like_cmd(path) {
        let mut c = Command::new("cmd.exe");
        c.args(["/C", &path.display().to_string(), "acp"]);
        c
    } else {
        let mut c = Command::new(path);
        c.arg("acp");
        c
    };
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    let mut child = cmd.spawn().map_err(|e| AppError::new("cursor", format!("เปิด cursor-agent ไม่ได้: {e}")))?;
    let mut stdin = child.stdin.take().ok_or_else(|| AppError::new("cursor", "ไม่มี stdin"))?;
    let stdout = child.stdout.take().ok_or_else(|| AppError::new("cursor", "ไม่มี stdout"))?;
    let mut reader = BufReader::new(stdout);
    let mut next_id = 1u64;
    let mut line = String::new();

    let init = rpc(
        &mut stdin,
        &mut reader,
        &mut line,
        &mut next_id,
        "initialize",
        json!({
            "protocolVersion": 1,
            "clientInfo": { "name": "BotAsk", "version": env!("CARGO_PKG_VERSION") },
            "clientCapabilities": { "fs": { "readTextFile": false, "writeTextFile": false } }
        }),
        cancel,
        Duration::from_secs(30),
    )?;
    let _ = init;

    // Some Cursor builds want an explicit authenticated session; ignore soft failures.
    let mut new_params = json!({ "cwd": cwd.map(|p| p.to_string_lossy().to_string()).unwrap_or_default(), "mcpServers": [] });
    if let Some(m) = model.filter(|m| !m.is_empty()) {
        new_params["model"] = json!(m);
    }
    let session = rpc(&mut stdin, &mut reader, &mut line, &mut next_id, "session/new", new_params, cancel, Duration::from_secs(60))?;
    let session_id = session
        .get("sessionId")
        .or_else(|| session.get("session_id"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::new("cursor", format!("session/new ไม่มี sessionId: {session}")))?
        .to_string();

    let prompt_params = json!({
        "sessionId": session_id,
        "prompt": [{ "type": "text", "text": prompt }]
    });
    write_req(&mut stdin, next_id, "session/prompt", prompt_params)?;
    let prompt_id = next_id;
    next_id += 1;

    let mut text = String::new();
    let deadline = Instant::now() + Duration::from_secs(600);
    loop {
        if cancel.is_cancelled() {
            let _ = child.kill();
            return Err(AppError::cancelled());
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            return Err(AppError::new("cursor_timeout", "Cursor Agent ไม่ตอบใน 10 นาที"));
        }
        line.clear();
        // Blocking read with short polls via set_read_timeout is awkward on pipes; read line-by-line.
        match reader.read_line(&mut line) {
            Ok(0) => {
                let _ = child.kill();
                return Err(AppError::new("cursor", "cursor-agent ปิด stdout กลางคัน"));
            }
            Ok(_) => {}
            Err(e) => {
                let _ = child.kill();
                return Err(AppError::new("cursor", format!("อ่าน ACP ไม่ได้: {e}")));
            }
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        if msg.get("method").and_then(|m| m.as_str()) == Some("session/update") {
            if let Some(chunk) = extract_text_delta(&msg["params"]) {
                if !chunk.is_empty() {
                    let _ = delta_tx.send(chunk.clone());
                    text.push_str(&chunk);
                }
            }
            continue;
        }
        if msg.get("id").and_then(|i| i.as_u64()) == Some(prompt_id) {
            if let Some(err) = msg.get("error") {
                let _ = child.kill();
                return Err(AppError::new("cursor", format!("session/prompt: {err}")));
            }
            // Final result may include leftover text.
            if let Some(chunk) = extract_text_delta(&msg["result"]) {
                if !chunk.is_empty() {
                    let _ = delta_tx.send(chunk.clone());
                    text.push_str(&chunk);
                }
            }
            break;
        }
    }

    let _ = writeln!(stdin, r#"{{"jsonrpc":"2.0","id":{next_id},"method":"session/cancel","params":{{"sessionId":"{session_id}"}}}}"#);
    let _ = child.kill();
    let _ = child.wait();
    if text.trim().is_empty() {
        return Err(AppError::new("cursor_empty", "Cursor Agent ไม่ได้ตอบข้อความ"));
    }
    Ok(CursorTurn { text })
}

fn write_req(stdin: &mut impl Write, id: u64, method: &str, params: Value) -> AppResult<()> {
    let msg = json!({"jsonrpc":"2.0","id": id, "method": method, "params": params});
    writeln!(stdin, "{msg}").map_err(|e| AppError::new("cursor", format!("เขียน ACP ไม่ได้: {e}")))?;
    stdin.flush().map_err(|e| AppError::new("cursor", format!("flush: {e}")))?;
    Ok(())
}

fn rpc(
    stdin: &mut impl Write,
    reader: &mut impl BufRead,
    line: &mut String,
    next_id: &mut u64,
    method: &str,
    params: Value,
    cancel: &CancellationToken,
    timeout: Duration,
) -> AppResult<Value> {
    let id = *next_id;
    *next_id += 1;
    write_req(stdin, id, method, params)?;
    let deadline = Instant::now() + timeout;
    loop {
        if cancel.is_cancelled() {
            return Err(AppError::cancelled());
        }
        if Instant::now() > deadline {
            return Err(AppError::new("cursor_timeout", format!("{method} หมดเวลา")));
        }
        line.clear();
        match reader.read_line(line) {
            Ok(0) => return Err(AppError::new("cursor", format!("{method}: process ปิด"))),
            Ok(_) => {}
            Err(e) => return Err(AppError::new("cursor", format!("อ่าน: {e}"))),
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        // Drain notifications while waiting for this id.
        if msg.get("method").is_some() && msg.get("id").is_none() {
            continue;
        }
        if msg.get("id").and_then(|i| i.as_u64()) != Some(id) {
            continue;
        }
        if let Some(err) = msg.get("error") {
            return Err(AppError::new("cursor", format!("{method}: {err}")));
        }
        return Ok(msg.get("result").cloned().unwrap_or(json!({})));
    }
}

fn extract_text_delta(v: &Value) -> Option<String> {
    // Common ACP shapes: update.sessionUpdate / content / text / agentMessageChunk
    if let Some(s) = v.as_str() {
        return Some(s.to_string());
    }
    if let Some(t) = v.pointer("/update/content/text").and_then(|x| x.as_str()) {
        return Some(t.to_string());
    }
    if let Some(t) = v.pointer("/update/text").and_then(|x| x.as_str()) {
        return Some(t.to_string());
    }
    if let Some(t) = v.pointer("/content/text").and_then(|x| x.as_str()) {
        return Some(t.to_string());
    }
    if let Some(t) = v.pointer("/text").and_then(|x| x.as_str()) {
        return Some(t.to_string());
    }
    if let Some(t) = v.pointer("/agentMessageChunk/content/text").and_then(|x| x.as_str()) {
        return Some(t.to_string());
    }
    if let Some(t) = v.pointer("/sessionUpdate/content/text").and_then(|x| x.as_str()) {
        return Some(t.to_string());
    }
    // Nested "update" object with type agent_message_chunk
    if let Some(u) = v.get("update") {
        let kind = u.get("sessionUpdate").or_else(|| u.get("type")).and_then(|x| x.as_str()).unwrap_or("");
        if kind.contains("message") || kind.contains("agent") || kind.is_empty() {
            if let Some(t) = u.pointer("/content/text").and_then(|x| x.as_str()) {
                return Some(t.to_string());
            }
            if let Some(t) = u.get("text").and_then(|x| x.as_str()) {
                return Some(t.to_string());
            }
        }
    }
    None
}
