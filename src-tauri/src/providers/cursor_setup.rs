//! Install Cursor Agent CLI (from ACP registry) and run `cursor-agent login` like OpenBot.

use super::cli::{find_binary, looks_like_cmd, ProviderBinary, ProviderKind, ProviderStatus};
use crate::state::state;
use ask_core::{AppError, AppResult};
use serde::Serialize;
use serde_json::Value;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use crate::state::emit;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;
use zip::ZipArchive;

const ACP_REGISTRY: &str = "https://raw.githubusercontent.com/agentclientprotocol/registry/main/cursor/agent.json";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorSetupResult {
    pub status: ProviderStatus,
    pub detail: String,
    pub verification_url: Option<String>,
    pub logged_in: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorAuthStatus {
    pub installed: bool,
    pub logged_in: bool,
    pub path: Option<String>,
    pub detail: String,
}

fn open_browser_now(url: &str) {
    // Cursor login URLs contain `&` — never pass them unquoted to `cmd /C start`.
    // Do not use explorer.exe: it treats https URLs as shell paths/search, not a browser open.
    #[cfg(windows)]
    {
        let _ = Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn();
        let escaped = url.replace('\'', "''");
        let _ = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &format!("Start-Process '{escaped}'"),
            ])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
}

/// Read one pipe on its own thread so an idle stderr cannot block stdout (and vice versa).
fn spawn_line_reader(stream: impl Read + Send + 'static, tx: mpsc::Sender<String>) {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) => {
                    if tx.send(line.clone()).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
}

/// Merge stdout/stderr lines without cross-blocking reads.
fn spawn_merged_lines(
    stdout: Option<impl Read + Send + 'static>,
    stderr: Option<impl Read + Send + 'static>,
) -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel();
    if let Some(out) = stdout {
        spawn_line_reader(out, tx.clone());
    }
    if let Some(err) = stderr {
        spawn_line_reader(err, tx);
    } else {
        drop(tx);
    }
    rx
}

fn run_cursor_capture(bin: &Path, args: &[&str], timeout: Duration) -> AppResult<String> {
    let mut child = spawn_cursor_cmd(bin, args)?;
    let lines = spawn_merged_lines(child.stdout.take(), child.stderr.take());
    let deadline = Instant::now() + timeout;
    let mut log = String::new();
    loop {
        let wait = deadline.saturating_duration_since(Instant::now()).min(Duration::from_millis(80));
        match lines.recv_timeout(wait) {
            Ok(line) => log.push_str(&line),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                // Pipes done — poll the process without spinning.
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        match child.try_wait() {
            Ok(Some(_)) => {
                while let Ok(line) = lines.try_recv() {
                    log.push_str(&line);
                }
                break;
            }
            Ok(None) => {
                if Instant::now() > deadline {
                    let _ = child.kill();
                    while let Ok(line) = lines.try_recv() {
                        log.push_str(&line);
                    }
                    break;
                }
            }
            Err(_) => break,
        }
    }
    Ok(log)
}

fn parse_logged_in(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    if t.contains("not logged in") || t.contains("unauthenticated") || t.trim().is_empty() {
        return false;
    }
    t.contains("logged in") || t.contains("@") || t.contains("email") || t.contains("account")
}

pub fn managed_bin(app: &AppHandle) -> PathBuf {
    state(app).data_dir.join("providers").join("cursor").join(if cfg!(windows) {
        "cursor-agent.cmd"
    } else {
        "cursor-agent"
    })
}

pub fn find_managed(app: &AppHandle) -> Option<ProviderBinary> {
    let p = managed_bin(app);
    if p.is_file() {
        Some(ProviderBinary { path: p })
    } else {
        None
    }
}

/// Resolve binary: managed install → PATH / common dirs.
pub fn resolve_cursor(app: &AppHandle) -> Option<ProviderBinary> {
    find_managed(app).or_else(|| find_binary(ProviderKind::Cursor))
}

fn archive_url_for_host(agent: &Value) -> AppResult<String> {
    let dist = agent
        .pointer("/distribution/binary")
        .ok_or_else(|| AppError::new("cursor_install", "registry ไม่มี distribution.binary"))?;
    #[cfg(all(windows, target_arch = "x86_64"))]
    let key = "windows-x86_64";
    #[cfg(all(windows, target_arch = "aarch64"))]
    let key = "windows-aarch64";
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    let key = "darwin-aarch64";
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    let key = "darwin-x86_64";
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    let key = "linux-x86_64";
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    let key = "linux-aarch64";
    #[cfg(not(any(
        all(windows, target_arch = "x86_64"),
        all(windows, target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64"),
    )))]
    let key = "windows-x86_64";

    dist.get(key)
        .and_then(|v| v.get("archive"))
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .ok_or_else(|| AppError::new("cursor_install", format!("registry ไม่มี archive สำหรับ {key}")))
}

fn extract_zip(zip_path: &Path, dest: &Path) -> AppResult<()> {
    let file = File::open(zip_path).map_err(|e| AppError::new("cursor_install", format!("เปิด zip ไม่ได้: {e}")))?;
    let mut archive = ZipArchive::new(file).map_err(|e| AppError::new("cursor_install", format!("อ่าน zip ไม่ได้: {e}")))?;
    let staging = dest.with_extension("staging");
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|e| AppError::new("cursor_install", format!("สร้างโฟลเดอร์ไม่ได้: {e}")))?;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| AppError::new("cursor_install", format!("zip entry: {e}")))?;
        let name = entry.name().replace('\\', "/");
        let Some(rel) = name.strip_prefix("dist-package/") else {
            continue;
        };
        if rel.is_empty() || rel.contains("..") {
            continue;
        }
        let out = staging.join(rel);
        if name.ends_with('/') {
            fs::create_dir_all(&out).ok();
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).ok();
        }
        let mut outfile =
            File::create(&out).map_err(|e| AppError::new("cursor_install", format!("เขียนไฟล์ไม่ได้: {e}")))?;
        std::io::copy(&mut entry, &mut outfile)
            .map_err(|e| AppError::new("cursor_install", format!("แตก zip ไม่ได้: {e}")))?;
    }

    let marker = staging.join(if cfg!(windows) {
        "cursor-agent.cmd"
    } else {
        "cursor-agent"
    });
    if !marker.is_file() {
        let _ = fs::remove_dir_all(&staging);
        return Err(AppError::new("cursor_install", "ในแพ็กเกจไม่มี cursor-agent"));
    }

    let _ = fs::remove_dir_all(dest);
    fs::rename(&staging, dest).map_err(|e| AppError::new("cursor_install", format!("ย้ายแพ็กเกจไม่ได้: {e}")))?;
    Ok(())
}

async fn download_to(url: &str, path: &Path) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).ok();
    }
    let resp = reqwest::Client::new()
        .get(url)
        .send()
        .await
        .map_err(|e| AppError::new("cursor_install", format!("ดาวน์โหลดไม่ได้: {e}")))?
        .error_for_status()
        .map_err(|e| AppError::new("cursor_install", format!("ดาวน์โหลดล้ม: {e}")))?;
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| AppError::new("cursor_install", format!("อ่านไฟล์ดาวน์โหลดไม่ได้: {e}")))?;
    fs::write(path, &bytes).map_err(|e| AppError::new("cursor_install", format!("บันทึก zip ไม่ได้: {e}")))?;
    Ok(())
}

/// Download + extract Cursor Agent CLI into the app data dir when missing.
#[tauri::command]
pub async fn cursor_ensure(app: AppHandle) -> AppResult<CursorSetupResult> {
    if let Some(bin) = resolve_cursor(&app) {
        let logged_in = auth_logged_in(&bin.path);
        return Ok(CursorSetupResult {
            status: status_from_bin(&bin),
            detail: if logged_in {
                "พบ Cursor CLI และเข้าสู่ระบบแล้ว".into()
            } else {
                "พบ Cursor CLI แล้ว — ยังไม่ได้เข้าสู่ระบบ".into()
            },
            verification_url: None,
            logged_in,
        });
    }

    let agent: Value = reqwest::Client::new()
        .get(ACP_REGISTRY)
        .send()
        .await
        .map_err(|e| AppError::new("cursor_install", format!("อ่าน registry ไม่ได้: {e}")))?
        .error_for_status()
        .map_err(|e| AppError::new("cursor_install", format!("registry ล้ม: {e}")))?
        .json()
        .await
        .map_err(|e| AppError::new("cursor_install", format!("parse registry ไม่ได้: {e}")))?;

    let url = archive_url_for_host(&agent)?;
    let dest = state(&app).data_dir.join("providers").join("cursor");
    let zip_path = state(&app).data_dir.join("providers").join("cursor-agent-package.zip");
    download_to(&url, &zip_path).await?;
    let dest_clone = dest.clone();
    let zip_clone = zip_path.clone();
    tokio::task::spawn_blocking(move || extract_zip(&zip_clone, &dest_clone))
        .await
        .map_err(|e| AppError::new("cursor_install", format!("thread: {e}")))??;
    let _ = fs::remove_file(&zip_path);

    let bin = find_managed(&app).ok_or_else(|| AppError::new("cursor_install", "ติดตั้งแล้วแต่ไม่พบ cursor-agent"))?;
    Ok(CursorSetupResult {
        status: status_from_bin(&bin),
        detail: format!("ติดตั้ง Cursor CLI แล้ว ({}) — กดเข้าสู่ระบบต่อ", agent.get("version").and_then(|v| v.as_str()).unwrap_or("?")),
        verification_url: None,
        logged_in: false,
    })
}

fn auth_logged_in(bin: &Path) -> bool {
    run_cursor_capture(bin, &["status"], Duration::from_secs(20))
        .ok()
        .is_some_and(|t| parse_logged_in(&t))
}

/// CLI install + login state for Settings.
#[tauri::command]
pub async fn cursor_auth_status(app: AppHandle) -> AppResult<CursorAuthStatus> {
    let Some(bin) = resolve_cursor(&app) else {
        return Ok(CursorAuthStatus {
            installed: false,
            logged_in: false,
            path: None,
            detail: "ยังไม่มี Cursor CLI — กดติดตั้งก่อน".into(),
        });
    };
    let path = bin.path.clone();
    let text = tokio::task::spawn_blocking(move || run_cursor_capture(&path, &["status"], Duration::from_secs(20)))
        .await
        .map_err(|e| AppError::new("cursor_status", format!("thread: {e}")))??;
    let logged_in = parse_logged_in(&text);
    Ok(CursorAuthStatus {
        installed: true,
        logged_in,
        path: Some(bin.path.display().to_string()),
        detail: if logged_in {
            let one = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("เข้าสู่ระบบแล้ว");
            one.to_string()
        } else {
            "ยังไม่ได้เข้าสู่ระบบ Cursor".into()
        },
    })
}

fn status_from_bin(bin: &ProviderBinary) -> ProviderStatus {
    ProviderStatus {
        id: "cursor".into(),
        label: "Cursor Agent".into(),
        found: true,
        path: Some(bin.path.display().to_string()),
        detail: "พบ CLI".into(),
    }
}

fn spawn_cursor_cmd(bin: &Path, args: &[&str]) -> AppResult<std::process::Child> {
    // Prefer the sibling .ps1 so we don't go cmd → powershell → node (cleaner pipes).
    let ps1 = bin.with_extension("ps1");
    let mut cmd = if ps1.is_file() {
        let mut c = Command::new("powershell.exe");
        let mut a = vec![
            "-NoProfile".into(),
            "-ExecutionPolicy".into(),
            "Bypass".into(),
            "-File".into(),
            ps1.display().to_string(),
        ];
        a.extend(args.iter().map(|s| (*s).to_string()));
        c.args(a);
        c
    } else if looks_like_cmd(bin) {
        let mut c = Command::new("cmd.exe");
        let mut a = vec!["/C".to_string(), bin.display().to_string()];
        a.extend(args.iter().map(|s| (*s).to_string()));
        c.args(a);
        c
    } else {
        let mut c = Command::new(bin);
        c.args(args);
        c
    };
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("NO_OPEN_BROWSER", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd.spawn().map_err(|e| AppError::new("cursor_login", format!("เปิด cursor-agent ไม่ได้: {e}")))
}

fn extract_https_url(text: &str) -> Option<String> {
    for token in text.split_whitespace() {
        let t = token.trim_matches(|c: char| c == '"' || c == '\'' || c == ')' || c == '(' || c == ',');
        if t.starts_with("https://") {
            return Some(t.to_string());
        }
    }
    // line-based fallback
    for line in text.lines() {
        if let Some(i) = line.find("https://") {
            let rest = &line[i..];
            let end = rest
                .find(|c: char| c.is_whitespace() || c == '"' || c == '\'')
                .unwrap_or(rest.len());
            return Some(rest[..end].to_string());
        }
    }
    None
}

/// Install if needed, then `cursor-agent login`. Opens the browser as soon as the link appears,
/// returns to the UI without waiting for the full browser confirmation (user taps ทดสอบ after).
#[tauri::command]
pub async fn cursor_login(app: AppHandle) -> AppResult<CursorSetupResult> {
    // Avoid cursor_ensure's status probe (slow) — only install when the binary is missing.
    if resolve_cursor(&app).is_none() {
        cursor_ensure(app.clone()).await?;
    }
    let bin = resolve_cursor(&app).ok_or_else(|| AppError::new("cursor_login", "ยังไม่มี cursor-agent"))?;
    let status = status_from_bin(&bin);

    let bin_path = bin.path.clone();
    let (url_tx, url_rx) = std::sync::mpsc::sync_channel::<Result<String, String>>(1);
    let app_bg = app.clone();

    std::thread::spawn(move || {
        let send_err = |m: String| {
            let _ = url_tx.send(Err(m));
        };
        let mut child = match spawn_cursor_cmd(&bin_path, &["login"]) {
            Ok(c) => c,
            Err(e) => {
                send_err(e.message);
                return;
            }
        };
        let lines = spawn_merged_lines(child.stdout.take(), child.stderr.take());
        let mut log = String::new();
        let mut sent_url = false;
        let deadline = Instant::now() + Duration::from_secs(300);
        while Instant::now() < deadline {
            let wait = deadline.saturating_duration_since(Instant::now()).min(Duration::from_millis(80));
            match lines.recv_timeout(wait) {
                Ok(line) => {
                    log.push_str(&line);
                    if !sent_url {
                        if let Some(u) = extract_https_url(&line) {
                            open_browser_now(&u);
                            // Push to UI immediately (do not wait for the invoke to return).
                            emit(&app_bg, "cursor-login-url", &u);
                            let _ = url_tx.send(Ok(u));
                            sent_url = true;
                        }
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    // Login waits on the browser after printing the URL — don't spin.
                    std::thread::sleep(Duration::from_millis(80));
                }
            }
            match child.try_wait() {
                Ok(Some(status)) => {
                    while let Ok(line) = lines.try_recv() {
                        log.push_str(&line);
                        if !sent_url {
                            if let Some(u) = extract_https_url(&line) {
                                open_browser_now(&u);
                                emit(&app_bg, "cursor-login-url", &u);
                                let _ = url_tx.send(Ok(u));
                                sent_url = true;
                            }
                        }
                    }
                    if !sent_url {
                        if status.success() {
                            let _ = url_tx.send(Ok(String::new()));
                        } else {
                            send_err(format!("login ล้มเหลว: {}", log.chars().take(400).collect::<String>()));
                        }
                    }
                    return;
                }
                Ok(None) => {}
                Err(e) => {
                    if !sent_url {
                        send_err(format!("รอ login ไม่ได้: {e}"));
                    }
                    return;
                }
            }
        }
        if !sent_url {
            let _ = child.kill();
            send_err("ไม่พบลิงก์เข้าสู่ระบบจาก cursor-agent".into());
        } else {
            // Keep waiting so the CLI can finish after the user confirms in the browser.
            let _ = child.wait();
        }
    });

    let url = tokio::task::spawn_blocking(move || url_rx.recv_timeout(Duration::from_secs(90)))
        .await
        .map_err(|e| AppError::new("cursor_login", format!("thread: {e}")))?
        .map_err(|_| AppError::new("cursor_login", "หมดเวลารอลิงก์เข้าสู่ระบบ"))?
        .map_err(|m| AppError::new("cursor_login", m))?;

    let verification_url = if url.is_empty() { None } else { Some(url.clone()) };
    if let Some(ref u) = verification_url {
        let _ = app.opener().open_url(u.clone(), None::<String>);
    }

    // Brief pause then re-check status (may still be pending).
    tokio::time::sleep(Duration::from_millis(800)).await;
    let logged_in = resolve_cursor(&app).is_some_and(|b| auth_logged_in(&b.path));

    Ok(CursorSetupResult {
        status,
        detail: if logged_in {
            "เข้าสู่ระบบ Cursor สำเร็จ".into()
        } else if verification_url.is_some() {
            "เปิดลิงก์เข้าสู่ระบบแล้ว — ยืนยันในเบราว์เซอร์ แล้วกดทดสอบการเชื่อมต่อ".into()
        } else {
            "รอยืนยันในเบราว์เซอร์ แล้วกดทดสอบการเชื่อมต่อ".into()
        },
        verification_url,
        logged_in,
    })
}
