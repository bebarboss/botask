//! Talk to the `botask-rdp` sidecar over JSON lines (`--json`). Credentials live in
//! Credential Manager; tool logs never receive the password.

use ask_core::{AppError, AppResult};
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use tauri::{AppHandle, Manager};

const SECRET_SERVICE: &str = "BotAsk/RDP";

static SIDE: Lazy<Mutex<Option<Side>>> = Lazy::new(|| Mutex::new(None));

struct Side {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<std::process::ChildStdout>,
}

fn secret_user(host: &str, username: &str) -> String {
    format!("{}/{}", host.trim().to_lowercase(), username.trim().to_lowercase())
}

pub fn set_password(host: &str, username: &str, password: &str) -> AppResult<()> {
    ask_core::credentials::Credentials::new(SECRET_SERVICE, &secret_user(host, username)).set_raw(password)
}

pub fn get_password(host: &str, username: &str) -> AppResult<Option<String>> {
    ask_core::credentials::Credentials::new(SECRET_SERVICE, &secret_user(host, username)).get()
}

pub fn password_status(host: &str, username: &str) -> (bool, Option<String>) {
    ask_core::credentials::Credentials::new(SECRET_SERVICE, &secret_user(host, username)).status()
}

pub fn delete_password(host: &str, username: &str) -> AppResult<()> {
    ask_core::credentials::Credentials::new(SECRET_SERVICE, &secret_user(host, username)).delete()
}

fn sidecar_exe(app: &AppHandle) -> AppResult<PathBuf> {
    let exe_dir = app.path().resource_dir().ok().and_then(|r| r.parent().map(|p| p.to_path_buf())).or_else(|| {
        std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf()))
    });
    let dir = exe_dir.ok_or_else(|| AppError::new("rdp_sidecar", "หาโฟลเดอร์แอปไม่เจอ"))?;
    // Tauri externalBin naming: botask-rdp-x86_64-pc-windows-msvc.exe next to the app
    for name in ["botask-rdp-x86_64-pc-windows-msvc.exe", "botask-rdp.exe"] {
        let p = dir.join(name);
        if p.is_file() {
            return Ok(p);
        }
    }
    // dev: workspace target
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/debug/botask-rdp.exe");
    let dev = dunce::canonicalize(&dev).unwrap_or(dev);
    if dev.is_file() {
        return Ok(dev);
    }
    Err(AppError::new(
        "rdp_sidecar",
        "ไม่พบ botask-rdp sidecar — รัน `cargo build -p botask-rdp` หรือติดตั้งแอปที่มี sidecar",
    ))
}

fn ensure_side(app: &AppHandle) -> AppResult<()> {
    let mut g = SIDE.lock();
    if let Some(s) = g.as_mut() {
        if s.child.try_wait().ok().flatten().is_none() {
            return Ok(());
        }
    }
    let exe = sidecar_exe(app)?;
    let mut cmd = Command::new(&exe);
    cmd.arg("--json").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().map_err(|e| AppError::new("rdp_sidecar", format!("เปิด sidecar ไม่ได้: {e}")))?;
    let stdin = child.stdin.take().ok_or_else(|| AppError::new("rdp_sidecar", "ไม่มี stdin"))?;
    let stdout = child.stdout.take().ok_or_else(|| AppError::new("rdp_sidecar", "ไม่มี stdout"))?;
    *g = Some(Side { child, stdin, stdout: BufReader::new(stdout) });
    Ok(())
}

fn call(app: &AppHandle, req: Value) -> AppResult<Value> {
    ensure_side(app)?;
    let mut g = SIDE.lock();
    let side = g.as_mut().ok_or_else(|| AppError::new("rdp_sidecar", "sidecar ไม่พร้อม"))?;
    let line = serde_json::to_string(&req)?;
    // never log the line — may contain password on connect
    writeln!(side.stdin, "{line}").map_err(|e| AppError::new("rdp_sidecar", format!("เขียนไม่ได้: {e}")))?;
    let mut resp = String::new();
    side.stdout.read_line(&mut resp).map_err(|e| AppError::new("rdp_sidecar", format!("อ่านไม่ได้: {e}")))?;
    let v: Value = serde_json::from_str(resp.trim()).map_err(|e| AppError::new("rdp_sidecar", format!("JSON เสีย: {e}")))?;
    if v.get("ok").and_then(|x| x.as_bool()) != Some(true) {
        let msg = v.get("error").and_then(|x| x.as_str()).unwrap_or("rdp error");
        return Err(AppError::new("rdp_error", msg));
    }
    Ok(v)
}

pub fn connect(app: &AppHandle, host: &str, username: &str, domain: Option<&str>) -> AppResult<Value> {
    let password = get_password(host, username)?.ok_or_else(|| {
        AppError::new("rdp_password", "ยังไม่มีรหัสผ่านสำหรับโฮสต์นี้ — บันทึกในหน้า Connect ก่อน")
    })?;
    let mut req = json!({"op":"connect","host":host,"username":username,"password":password});
    if let Some(d) = domain.filter(|d| !d.is_empty()) {
        req["domain"] = json!(d);
    }
    let v = call(app, req)?;
    Ok(v.get("status").cloned().unwrap_or(json!({})))
}

pub fn run_command(app: &AppHandle, command: &str, timeout_ms: Option<u64>) -> AppResult<Value> {
    let mut req = json!({"op":"run_command","command":command});
    if let Some(t) = timeout_ms {
        req["timeout_ms"] = json!(t);
    }
    let v = call(app, req)?;
    Ok(json!({"result": v.get("result"), "status": v.get("status")}))
}

pub fn status(app: &AppHandle) -> AppResult<Value> {
    let v = call(app, json!({"op":"status"}))?;
    Ok(v.get("status").cloned().unwrap_or(json!({})))
}

pub fn disconnect(app: &AppHandle) -> AppResult<Value> {
    let v = call(app, json!({"op":"disconnect"}))?;
    Ok(v.get("status").cloned().unwrap_or(json!({})))
}

pub fn shutdown() {
    let mut g = SIDE.lock();
    if let Some(mut s) = g.take() {
        let _ = s.child.kill();
        let _ = s.child.wait();
    }
}

#[tauri::command]
pub fn rdp_list_hosts(app: AppHandle) -> AppResult<Vec<Value>> {
    let st = crate::state::state(&app);
    let s = st.settings();
    Ok(s.rdp_hosts
        .iter()
        .map(|h| {
            let (has, last4) = password_status(&h.host, &h.username);
            json!({
                "host": h.host, "username": h.username, "domain": h.domain, "label": h.label,
                "hasPassword": has, "passwordLast4": last4,
            })
        })
        .collect())
}

#[tauri::command]
pub fn rdp_save_host(app: AppHandle, host: crate::settings::RdpHost, password: Option<String>) -> AppResult<crate::settings::Settings> {
    let host_name = host.host.trim().to_string();
    let username = host.username.trim().to_string();
    if host_name.is_empty() || username.is_empty() {
        return Err(AppError::new("rdp_host", "ต้องระบุ host และ username"));
    }
    if let Some(p) = password.filter(|p| !p.is_empty()) {
        set_password(&host_name, &username, &p)?;
    }
    let domain = host.domain.trim().to_string();
    let label = if host.label.trim().is_empty() {
        host_name.clone()
    } else {
        host.label.trim().to_string()
    };
    let st = crate::state::state(&app);
    st.update_settings(|s| {
        s.rdp_hosts.retain(|h| !(h.host.eq_ignore_ascii_case(&host_name) && h.username.eq_ignore_ascii_case(&username)));
        s.rdp_hosts.push(crate::settings::RdpHost { host: host_name.clone(), username: username.clone(), domain, label });
    })
}

#[tauri::command]
pub fn rdp_delete_host(app: AppHandle, host: String, username: String) -> AppResult<crate::settings::Settings> {
    let _ = delete_password(&host, &username);
    let st = crate::state::state(&app);
    st.update_settings(|s| {
        s.rdp_hosts.retain(|h| !(h.host.eq_ignore_ascii_case(&host) && h.username.eq_ignore_ascii_case(&username)));
    })
}
