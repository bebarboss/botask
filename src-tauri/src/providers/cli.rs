//! Locate `cursor-agent` / `claude` on Windows (PATH + common install dirs).

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind {
    Gateway,
    Cursor,
    Claude,
}

impl ProviderKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gateway => "gateway",
            Self::Cursor => "cursor",
            Self::Claude => "claude",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Gateway => "Gateway องค์กร",
            Self::Cursor => "Cursor Agent",
            Self::Claude => "Claude Code",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderStatus {
    pub id: String,
    pub label: String,
    pub found: bool,
    pub path: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct ProviderBinary {
    pub path: PathBuf,
}

pub fn discover(kind: ProviderKind) -> ProviderStatus {
    match kind {
        ProviderKind::Gateway => ProviderStatus {
            id: "gateway".into(),
            label: kind.label().into(),
            found: true,
            path: None,
            detail: "LiteLLM gateway".into(),
        },
        ProviderKind::Cursor | ProviderKind::Claude => {
            match find_binary(kind) {
                Some(b) => ProviderStatus {
                    id: kind.as_str().into(),
                    label: kind.label().into(),
                    found: true,
                    path: Some(b.path.display().to_string()),
                    detail: "พบ CLI".into(),
                },
                None => ProviderStatus {
                    id: kind.as_str().into(),
                    label: kind.label().into(),
                    found: false,
                    path: None,
                    detail: match kind {
                        ProviderKind::Cursor => "ไม่พบ cursor-agent — ติดตั้ง Cursor CLI แล้วลองใหม่".into(),
                        ProviderKind::Claude => "ไม่พบ claude — ติดตั้ง Claude Code CLI แล้วลองใหม่".into(),
                        ProviderKind::Gateway => String::new(),
                    },
                },
            }
        }
    }
}

pub fn find_binary(kind: ProviderKind) -> Option<ProviderBinary> {
    let names: &[&str] = match kind {
        ProviderKind::Cursor => &["cursor-agent.exe", "cursor-agent.cmd", "cursor-agent"],
        ProviderKind::Claude => &["claude.exe", "claude.cmd", "claude"],
        ProviderKind::Gateway => return None,
    };
    if let Some(p) = which_on_path(names) {
        return Some(ProviderBinary { path: p });
    }
    for dir in windows_fallback_dirs(kind) {
        for name in names {
            let p = dir.join(name);
            if p.is_file() {
                return Some(ProviderBinary { path: p });
            }
        }
    }
    None
}

fn which_on_path(names: &[&str]) -> Option<PathBuf> {
    for name in names {
        if let Ok(out) = Command::new("where.exe").arg(name).output() {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                if let Some(line) = text.lines().map(str::trim).find(|l| !l.is_empty()) {
                    let p = PathBuf::from(line);
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
        }
    }
    None
}

fn windows_fallback_dirs(kind: ProviderKind) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let user = std::env::var_os("USERPROFILE").map(PathBuf::from);
    match kind {
        ProviderKind::Cursor => {
            if let Some(l) = &local {
                // OpenBot path: %LOCALAPPDATA%\cursor-agent\cursor-agent.cmd
                dirs.push(l.join("cursor-agent"));
                dirs.push(l.join("Programs").join("cursor"));
                dirs.push(l.join("Programs").join("Cursor"));
                dirs.push(l.join("BotAsk").join("providers").join("cursor"));
            }
            if let Some(u) = &user {
                dirs.push(u.join("AppData").join("Local").join("cursor-agent"));
                dirs.push(u.join(".local").join("bin"));
            }
        }
        ProviderKind::Claude => {
            if let Some(l) = &local {
                dirs.push(l.join("Programs").join("claude"));
            }
            if let Some(u) = &user {
                dirs.push(u.join("AppData").join("Roaming").join("npm"));
                dirs.push(u.join(".local").join("bin"));
            }
        }
        ProviderKind::Gateway => {}
    }
    dirs.into_iter().filter(|d| d.is_dir()).collect()
}

pub fn looks_like_cmd(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"))
}
