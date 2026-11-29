//! `%APPDATA%\<App>\` layout shared by the family.

use crate::errors::{AppError, AppResult};
use std::path::PathBuf;

/// `%APPDATA%\<app_name>` (created on first use).
pub fn app_dir(app_name: &str) -> AppResult<PathBuf> {
    let base = dirs::config_dir().ok_or_else(|| AppError::new("appdata", "หาโฟลเดอร์ %APPDATA% ไม่เจอ"))?;
    let dir = base.join(app_name);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// A sub-folder of the app dir (created on first use).
pub fn sub_dir(app_name: &str, name: &str) -> AppResult<PathBuf> {
    let dir = app_dir(app_name)?.join(name);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// VS Code's `chatLanguageModels.json` candidates (stable, then Insiders).
pub fn vscode_model_files() -> Vec<PathBuf> {
    let Some(base) = dirs::config_dir() else { return vec![] };
    ["Code", "Code - Insiders"]
        .iter()
        .map(|d| base.join(d).join("User").join("chatLanguageModels.json"))
        .filter(|p| p.is_file())
        .collect()
}
