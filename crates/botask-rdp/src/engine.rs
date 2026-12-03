//! Session engine. Mock mode (`BOTASK_RDP_MOCK=1`) synthesises clipboard markers.
//! Otherwise a live IronRDP session types into the remote desktop and reads results
//! back through CLIPRDR.

use crate::live::LiveSession;
use botask_rdp::{
    parse_clipboard, wrap_command, CommandResult, LastCommandFate, MarkerId, SessionState, SessionStatus,
};

pub struct Engine {
    status: SessionStatus,
    password: String,
    mock: bool,
    live: Option<LiveSession>,
}

impl Engine {
    pub fn new() -> Self {
        let mock = std::env::var("BOTASK_RDP_MOCK").ok().as_deref() == Some("1");
        Self {
            status: SessionStatus::disconnected(),
            password: String::new(),
            mock,
            live: None,
        }
    }

    pub fn status(&self) -> SessionStatus {
        self.status.clone()
    }

    pub fn disconnect(&mut self) {
        if let Some(live) = self.live.take() {
            live.stop();
        }
        self.password.clear();
        self.status = SessionStatus::disconnected();
    }

    pub fn connect(&mut self, host: &str, username: &str, password: &str, domain: Option<&str>) -> Result<(), String> {
        let host = host.trim();
        let username = username.trim();
        if host.is_empty() || username.is_empty() {
            return Err("ต้องระบุ host และ username".into());
        }
        if password.is_empty() && !self.mock {
            return Err("ต้องระบุรหัสผ่าน (เก็บใน Credential Manager ของแอป)".into());
        }
        if let Some(live) = self.live.take() {
            live.stop();
        }
        self.status.state = SessionState::Connecting;
        self.status.host = host.to_string();
        self.status.username = if let Some(d) = domain.filter(|d| !d.is_empty()) {
            format!("{d}\\{username}")
        } else {
            username.to_string()
        };
        self.password = password.to_string();
        self.status.last_command_fate = LastCommandFate::None;
        self.status.detail.clear();

        if self.mock {
            self.status.state = SessionState::Connected;
            self.status.detail = "mock".into();
            return Ok(());
        }

        match LiveSession::start(host, username, password, domain) {
            Ok(live) => {
                self.live = Some(live);
                self.status.state = SessionState::Connected;
                self.status.detail = "ironrdp".into();
                Ok(())
            }
            Err(e) => {
                self.status.state = SessionState::Disconnected;
                self.password.clear();
                self.status.detail = e.clone();
                Err(e)
            }
        }
    }

    pub fn run_command(&mut self, command: &str, timeout_ms: u64) -> Result<CommandResult, String> {
        if self.status.state != SessionState::Connected && self.status.state != SessionState::Reconnecting {
            return Err("ยังไม่ได้เชื่อมต่อ RDP — เรียก rdp_connect ก่อน".into());
        }
        let command = command.trim();
        if command.is_empty() {
            return Err("คำสั่งว่าง".into());
        }
        if command.to_lowercase().contains(self.password.to_lowercase().as_str()) && self.password.len() >= 4 {
            return Err("คำสั่งมีรหัสผ่านปน — ปฏิเสธ".into());
        }

        let marker = MarkerId::new();
        let script = wrap_command(command, &marker);

        if self.mock {
            let fake = format!(
                "{}\n(mock) {}\nEXIT:0\n{}\n",
                marker.start_token(),
                command.chars().take(200).collect::<String>(),
                marker.end_token()
            );
            let parsed = parse_clipboard(&fake, &marker).map_err(|e| e.to_string())?;
            self.status.last_command_fate = LastCommandFate::Succeeded;
            let _ = script;
            return Ok(parsed);
        }

        let Some(live) = self.live.as_ref() else {
            self.status.last_command_fate = LastCommandFate::Unknown;
            return Err("ไม่มีเซสชัน IronRDP".into());
        };

        match live.run_command(command, timeout_ms) {
            Ok(r) => {
                self.status.last_command_fate = LastCommandFate::Succeeded;
                Ok(r)
            }
            Err(e) => {
                // Session may have dropped mid-command — never auto-retry.
                self.status.last_command_fate = LastCommandFate::Unknown;
                Err(e)
            }
        }
    }
}
