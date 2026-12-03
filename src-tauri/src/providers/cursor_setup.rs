//! Install Cursor Agent CLI (from ACP registry) and run `cursor-agent login` like OpenBot.

use super::cli::{find_binary, looks_like_cmd, ProviderBinary, ProviderKind, ProviderStatus};
use crate::state::state;
use ask_core::{AppError, AppResult};
use serde::Serialize;
use serde_json::Value;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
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
        return Ok(CursorSetupResult {
            status: status_from_bin(&bin),
            detail: "พบ Cursor CLI แล้ว".into(),
            verification_url: None,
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
        detail: format!("ติดตั้ง Cursor CLI แล้ว ({})", agent.get("version").and_then(|v| v.as_str()).unwrap_or("?")),
        verification_url: None,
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
    let mut cmd = if looks_like_cmd(bin) {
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
        cmd.creation_flags(0x0800_0000);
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

/// Install if needed, then `cursor-agent login` and open the verification URL.
#[tauri::command]
pub async fn cursor_login(app: AppHandle) -> AppResult<CursorSetupResult> {
    let ensured = cursor_ensure(app.clone()).await?;
    let bin = resolve_cursor(&app).ok_or_else(|| AppError::new("cursor_login", "ยังไม่มี cursor-agent"))?;

    let bin_path = bin.path.clone();
    let result = tokio::task::spawn_blocking(move || -> AppResult<(Option<String>, String)> {
        let mut child = spawn_cursor_cmd(&bin_path, &["login"])?;
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let mut url: Option<String> = None;
        let mut log = String::new();
        let deadline = Instant::now() + Duration::from_secs(180);

        let mut readers: Vec<Box<dyn BufRead + Send>> = Vec::new();
        if let Some(out) = stdout {
            readers.push(Box::new(BufReader::new(out)));
        }
        if let Some(err) = stderr {
            readers.push(Box::new(BufReader::new(err)));
        }

        // Poll lines until we see a URL or the process exits.
        let mut line = String::new();
        while Instant::now() < deadline {
            let mut progressed = false;
            for r in readers.iter_mut() {
                line.clear();
                match r.read_line(&mut line) {
                    Ok(0) => {}
                    Ok(_) => {
                        progressed = true;
                        log.push_str(&line);
                        if url.is_none() {
                            url = extract_https_url(&line);
                        }
                    }
                    Err(_) => {}
                }
            }
            if url.is_some() {
                break;
            }
            match child.try_wait() {
                Ok(Some(status)) => {
                    if !status.success() && url.is_none() {
                        return Err(AppError::new(
                            "cursor_login",
                            format!("login ล้มเหลว: {}", log.chars().take(400).collect::<String>()),
                        ));
                    }
                    break;
                }
                Ok(None) => {
                    if !progressed {
                        std::thread::sleep(Duration::from_millis(80));
                    }
                }
                Err(e) => return Err(AppError::new("cursor_login", format!("รอ login ไม่ได้: {e}"))),
            }
        }

        // Keep waiting for login completion in background-ish: join with remaining timeout.
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            let _ = child.kill();
            return Err(AppError::new("cursor_login", "หมดเวลารอลิงก์เข้าสู่ระบบ"));
        }
        // Drain a bit more after URL so browser can finish.
        let wait_end = Instant::now() + remaining.min(Duration::from_secs(120));
        while Instant::now() < wait_end {
            match child.try_wait() {
                Ok(Some(status)) => {
                    if status.success() {
                        return Ok((url, "เข้าสู่ระบบ Cursor สำเร็จ".into()));
                    }
                    return Err(AppError::new(
                        "cursor_login",
                        format!("login ไม่สำเร็จ: {}", log.chars().take(400).collect::<String>()),
                    ));
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(200)),
                Err(e) => return Err(AppError::new("cursor_login", format!("{e}"))),
            }
        }
        // URL was shown — user may still be in browser; leave process, report pending.
        if url.is_some() {
            return Ok((url, "เปิดลิงก์เข้าสู่ระบบแล้ว — ยืนยันในเบราว์เซอร์แล้วลองสั่งงานอีกครั้ง".into()));
        }
        let _ = child.kill();
        Err(AppError::new("cursor_login", "ไม่พบลิงก์เข้าสู่ระบบจาก cursor-agent"))
    })
    .await
    .map_err(|e| AppError::new("cursor_login", format!("thread: {e}")))??;

    let (url, detail) = result;
    if let Some(ref u) = url {
        let _ = app.opener().open_url(u.clone(), None::<String>);
    }

    Ok(CursorSetupResult {
        status: ensured.status,
        detail,
        verification_url: url,
    })
}
