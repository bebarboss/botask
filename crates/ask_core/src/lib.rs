//! `ask_core` — the parts every *Ask app shares (BotAsk, DocAsk, IncAsk, CaseAsk):
//! the LiteLLM gateway client, Windows Credential Manager storage, signed updates,
//! `%APPDATA%` paths, VS Code model import and secret redaction.

pub mod credentials;
pub mod errors;
pub mod gateway;
pub mod paths;
pub mod quota;
pub mod redact;
pub mod tokens;
pub mod updater;
pub mod vscode;

pub use errors::{AppError, AppResult};
pub use tokio_util::sync::CancellationToken;
