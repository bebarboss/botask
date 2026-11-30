//! One error type for the whole app family. It serialises to `{code, message, status}` so the
//! frontend can show the Thai message as is. Messages never contain the virtual key
//! (see `redact`).

use serde::Serialize;

pub const MSG_429: &str = "เกินโควตา RPM, TPM หรือ budget ของ key — รอสักครู่หรือติดต่อผู้ดูแล gateway";
pub const MSG_401: &str = "Virtual key ไม่ถูกต้องหรือหมดอายุ";
pub const MSG_UNREACHABLE: &str = "ต่อ gateway ไม่ได้ — ตรวจ VPN / เครือข่ายองค์กร";

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AppError {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<u16>,
    /// 429: seconds from the `Retry-After` header (internal, not sent to the UI)
    #[serde(skip)]
    pub retry_after_secs: Option<u64>,
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self { code: code.into(), message: message.into(), status: None, retry_after_secs: None }
    }

    pub fn is_rate_limited(&self) -> bool {
        self.code == "http_429"
    }

    pub fn no_key() -> Self {
        Self::new("no_key", "ยังไม่ได้ตั้ง Virtual key — ไปที่ ตั้งค่า › Gateway")
    }

    pub fn cancelled() -> Self {
        Self::new("cancelled", "หยุดแล้ว")
    }

    /// Map an HTTP status + body from the gateway to a Thai message.
    pub fn from_status(status: u16, body: &str) -> Self {
        let detail = extract_detail(body);
        let (code, message) = match status {
            400 => ("http_400", format!("gateway ไม่รับคำขอ: {detail}")),
            401 | 403 => ("http_401", MSG_401.to_string()),
            404 => ("http_404", format!("ไม่พบ endpoint หรือโมเดลนี้บน gateway: {detail}")),
            408 => ("http_timeout", "gateway ตอบช้าเกินไป".to_string()),
            413 => ("http_413", "ข้อความยาวเกินที่ gateway รับได้".to_string()),
            429 => ("http_429", MSG_429.to_string()),
            500..=599 => ("http_5xx", format!("gateway มีปัญหา ({status}): {detail}")),
            _ => ("http_other", format!("gateway ตอบ {status}: {detail}")),
        };
        Self { code: code.into(), message, status: Some(status), retry_after_secs: None }
    }

    /// Transport-level failures (gateway unreachable, 5xx, timeouts) — the agent pauses and waits.
    pub fn is_gateway_down(&self) -> bool {
        matches!(self.code.as_str(), "unreachable" | "http_5xx" | "http_timeout" | "stream_broken")
    }
}

fn extract_detail(body: &str) -> String {
    let v: Option<serde_json::Value> = serde_json::from_str(body).ok();
    let msg = v
        .as_ref()
        .and_then(|v| {
            v.pointer("/error/message")
                .or_else(|| v.get("detail"))
                .or_else(|| v.get("message"))
                .and_then(|m| m.as_str())
                .map(str::to_string)
        })
        .unwrap_or_else(|| body.chars().take(300).collect());
    msg.trim().to_string()
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for AppError {}

impl From<reqwest::Error> for AppError {
    fn from(e: reqwest::Error) -> Self {
        if e.is_timeout() {
            return Self::new("http_timeout", "gateway ตอบช้าเกินไป (timeout)");
        }
        if e.is_connect() || e.is_request() {
            return Self::new("unreachable", MSG_UNREACHABLE);
        }
        if let Some(s) = e.status() {
            return Self::from_status(s.as_u16(), "");
        }
        if e.is_body() || e.is_decode() {
            return Self::new("stream_broken", "การเชื่อมต่อกับ gateway หลุดระหว่างรับข้อมูล");
        }
        Self::new("http", format!("เรียก gateway ไม่สำเร็จ: {}", e.without_url()))
    }
}

impl From<keyring::Error> for AppError {
    fn from(e: keyring::Error) -> Self {
        Self::new("keyring", format!("Windows Credential Manager: {e}"))
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        Self::new("io", format!("อ่าน/เขียนไฟล์ไม่ได้: {e}"))
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        Self::new("json", format!("ข้อมูล JSON ไม่ถูกต้อง: {e}"))
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        Self::new("db", format!("ฐานข้อมูล: {e}"))
    }
}

impl From<tauri::Error> for AppError {
    fn from(e: tauri::Error) -> Self {
        Self::new("tauri", e.to_string())
    }
}
