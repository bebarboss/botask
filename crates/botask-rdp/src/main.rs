//! BotAsk RDP sidecar.
//!
//! Modes:
//! * default / `--mcp` — MCP over stdio (Connect › ปลั๊กอิน or bundled plugin)
//! * `--json` — one JSON request per stdin line (used by BotAsk's built-in `rdp_*` tools)
//!
//! The IronRDP wire session is behind [`engine::Engine`]. Until a live host is configured the
//! engine stays in mock/disconnected modes; marker parse/wrap is always real (`botask_rdp`).

mod engine;
mod live;
mod mcp_serve;

use anyhow::{Context, Result};
use botask_rdp::{CommandResult, SessionStatus, DEFAULT_COMMAND_TIMEOUT_MS};
use engine::Engine;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, Write};
use std::sync::Arc;

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Request {
    Connect { host: String, username: String, password: String, domain: Option<String> },
    RunCommand { command: String, timeout_ms: Option<u64> },
    Status,
    Disconnect,
    Ping,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Response {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<SessionStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<CommandResult>,
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mcp = args.iter().any(|a| a == "--mcp") || !args.iter().any(|a| a == "--json");
    if args.iter().any(|a| a == "--json") {
        return run_json();
    }
    if mcp {
        return mcp_serve::run();
    }
    run_json()
}

fn run_json() -> Result<()> {
    let engine = Arc::new(Mutex::new(Engine::new()));
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let line = line.context("read stdin")?;
        if line.trim().is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<Request>(&line) {
            Ok(req) => handle(&engine, req),
            Err(e) => Response { ok: false, error: Some(format!("bad_request: {e}")), status: None, result: None },
        };
        serde_json::to_writer(&mut stdout, &resp)?;
        stdout.write_all(b"\n")?;
        stdout.flush()?;
    }
    Ok(())
}

fn handle(engine: &Arc<Mutex<Engine>>, req: Request) -> Response {
    let mut eng = engine.lock();
    match req {
        Request::Ping => Response { ok: true, error: None, status: Some(eng.status()), result: None },
        Request::Status => Response { ok: true, error: None, status: Some(eng.status()), result: None },
        Request::Disconnect => {
            eng.disconnect();
            Response { ok: true, error: None, status: Some(eng.status()), result: None }
        }
        Request::Connect { host, username, password, domain } => match eng.connect(&host, &username, &password, domain.as_deref()) {
            Ok(()) => Response { ok: true, error: None, status: Some(eng.status()), result: None },
            Err(e) => Response { ok: false, error: Some(e), status: Some(eng.status()), result: None },
        },
        Request::RunCommand { command, timeout_ms } => {
            let timeout = timeout_ms.unwrap_or(DEFAULT_COMMAND_TIMEOUT_MS);
            match eng.run_command(&command, timeout) {
                Ok(result) => Response { ok: true, error: None, status: Some(eng.status()), result: Some(result) },
                Err(e) => Response { ok: false, error: Some(e), status: Some(eng.status()), result: None },
            }
        }
    }
}

/// Shared by JSON and MCP front-ends.
pub(crate) fn connect(engine: &Arc<Mutex<Engine>>, host: &str, username: &str, password: &str, domain: Option<&str>) -> Result<SessionStatus, String> {
    let mut eng = engine.lock();
    eng.connect(host, username, password, domain)?;
    Ok(eng.status())
}

pub(crate) fn run_command(engine: &Arc<Mutex<Engine>>, command: &str, timeout_ms: u64) -> Result<(CommandResult, SessionStatus), String> {
    let mut eng = engine.lock();
    let r = eng.run_command(command, timeout_ms)?;
    Ok((r, eng.status()))
}

pub(crate) fn status(engine: &Arc<Mutex<Engine>>) -> SessionStatus {
    engine.lock().status()
}

pub(crate) fn disconnect(engine: &Arc<Mutex<Engine>>) -> SessionStatus {
    let mut eng = engine.lock();
    eng.disconnect();
    eng.status()
}
