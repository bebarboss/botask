//! Shared app state (managed by Tauri).

use crate::settings::{self, Settings};
use ask_core::gateway::{Gateway, GatewayStatus};
use ask_core::{AppError, AppResult, CancellationToken};
use parking_lot::{Mutex, RwLock};
use rusqlite::Connection;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use tauri::{AppHandle, Emitter, Manager};

pub struct Running {
    pub task_id: String,
    pub bot_id: String,
    pub cancel: CancellationToken,
}

pub struct AppState {
    pub db: Mutex<Connection>,
    pub settings: RwLock<Settings>,
    pub data_dir: PathBuf,
    /// chat id → the task running in it
    pub running: Mutex<HashMap<String, Running>>,
    /// approval id → where to send the decision
    pub approvals: Mutex<HashMap<String, tokio::sync::oneshot::Sender<crate::approval::Decision>>>,
    /// task id → tools allowed "for this task"
    pub task_allow: Mutex<HashMap<String, HashSet<String>>>,
    pub gateway_status: Mutex<GatewayStatus>,
    /// tokens-per-minute window of the gateway key (shared by every bot and routine)
    pub quota: Mutex<ask_core::quota::TokenWindow>,
    /// main window shown (someone is looking) — otherwise approvals also raise a notification
    pub window_visible: AtomicBool,
    pub browser: tokio::sync::Mutex<Option<crate::browser::Browser>>,
    pub browser_view: Mutex<crate::browser::BrowserView>,
    /// Once the bot/user has used Chrome, keep a minimized instance until BotAsk exits.
    pub chrome_wanted: AtomicBool,
    pub chrome_keeper_started: AtomicBool,
    #[cfg(windows)]
    pub desktop: crate::desktop::DesktopHandle,
}

impl AppState {
    pub fn new(data_dir: PathBuf, conn: Connection) -> Self {
        let settings = Settings::load(&conn);
        Self {
            db: Mutex::new(conn),
            settings: RwLock::new(settings),
            data_dir,
            running: Mutex::new(HashMap::new()),
            approvals: Mutex::new(HashMap::new()),
            task_allow: Mutex::new(HashMap::new()),
            gateway_status: Mutex::new(GatewayStatus::Ok),
            quota: Mutex::new(Default::default()),
            window_visible: AtomicBool::new(true),
            browser: tokio::sync::Mutex::new(None),
            browser_view: Mutex::new(Default::default()),
            chrome_wanted: AtomicBool::new(false),
            chrome_keeper_started: AtomicBool::new(false),
            #[cfg(windows)]
            desktop: crate::desktop::DesktopHandle::start(),
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings.read().clone()
    }

    pub fn update_settings(&self, f: impl FnOnce(&mut Settings)) -> AppResult<Settings> {
        let mut s = self.settings.write();
        f(&mut s);
        s.save(&self.db.lock())?;
        Ok(s.clone())
    }

    pub fn gateway(&self) -> AppResult<Gateway> {
        let url = self.settings.read().gateway_url.clone();
        if url.is_empty() {
            return Err(AppError::new("no_gateway", "ยังไม่ได้ตั้ง Gateway URL"));
        }
        let key = settings::credentials().require()?;
        Ok(Gateway::new(&url, &key))
    }

    pub fn snapshots_dir(&self) -> PathBuf {
        self.data_dir.join("snapshots")
    }

    pub fn chrome_profile_dir(&self) -> PathBuf {
        self.data_dir.join("chrome-profile")
    }
}

pub fn state(app: &AppHandle) -> tauri::State<'_, AppState> {
    app.state::<AppState>()
}

/// Emit to the UI; failures (no window) are fine.
pub fn emit<S: Serialize + Clone>(app: &AppHandle, event: &str, payload: S) {
    let _ = app.emit(event, payload);
}
