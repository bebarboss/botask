//! Virtual-key storage in Windows Credential Manager only. The key never touches a file, a log
//! line, a command-line argument or the frontend (the UI only ever receives the last 4 chars).

use crate::errors::{AppError, AppResult};
use crate::redact::last4;

pub struct Credentials {
    service: String,
    user: String,
}

impl Credentials {
    /// e.g. `Credentials::new("BotAsk/LiteLLM Gateway", "virtual-key")`
    pub fn new(service: &str, user: &str) -> Self {
        Self { service: service.into(), user: user.into() }
    }

    fn entry(&self) -> AppResult<keyring::Entry> {
        Ok(keyring::Entry::new(&self.service, &self.user)?)
    }

    pub fn validate(key: &str) -> AppResult<()> {
        let k = key.trim();
        if k.len() < 8 || k.chars().any(char::is_whitespace) {
            return Err(AppError::new("key_format", "รูปแบบ Virtual key ไม่ถูกต้อง (สั้นเกินไปหรือมีช่องว่าง)"));
        }
        Ok(())
    }

    pub fn set(&self, key: &str) -> AppResult<()> {
        Self::validate(key)?;
        self.entry()?.set_password(key.trim())?;
        Ok(())
    }

    /// Store any secret string (MCP env, passwords) — no virtual-key format check.
    pub fn set_raw(&self, value: &str) -> AppResult<()> {
        let v = value.trim();
        if v.is_empty() {
            return Err(AppError::new("secret_empty", "ค่าว่าง"));
        }
        self.entry()?.set_password(v)?;
        Ok(())
    }

    pub fn get(&self) -> AppResult<Option<String>> {
        match self.entry()?.get_password() {
            Ok(k) => Ok(Some(k)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn require(&self) -> AppResult<String> {
        self.get()?.ok_or_else(AppError::no_key)
    }

    pub fn delete(&self) -> AppResult<()> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.into()),
        }
    }

    /// `(has_key, last4)` — all the UI ever learns about the key.
    pub fn status(&self) -> (bool, Option<String>) {
        match self.get() {
            Ok(Some(k)) => (true, Some(last4(&k))),
            _ => (false, None),
        }
    }
}
