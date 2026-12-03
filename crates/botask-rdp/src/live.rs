//! Live IronRDP session: connect headless, type into the remote desktop, exchange clipboard
//! via CLIPRDR (Windows `WinClipboard` + a Win32 message pump on the session thread).

use botask_rdp::{parse_clipboard, wrap_command, CommandResult, MarkerId};
use ironrdp::client::config::{ClipboardType, ConfigBuilder, Destination};
use ironrdp::client::rdp::{RdpClient, RdpInputEvent, RdpOutputEvent};
use ironrdp::input::{Database as InputDatabase, Operation, Scancode};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot, watch};

const LWIN: u16 = 0xE05B;
const KEY_R: u16 = 0x13;
const ENTER: u16 = 0x1C;
const LCTRL: u16 = 0x1D;
const KEY_V: u16 = 0x2F;

enum Cmd {
    Run {
        command: String,
        timeout_ms: u64,
        reply: oneshot::Sender<Result<CommandResult, String>>,
    },
    Stop,
}

pub struct LiveSession {
    cmd_tx: std::sync::mpsc::Sender<Cmd>,
    ready: watch::Receiver<bool>,
    join: Option<JoinHandle<()>>,
    stopped: Arc<AtomicBool>,
}

impl LiveSession {
    pub fn start(host: &str, username: &str, password: &str, domain: Option<&str>) -> Result<Self, String> {
        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<Cmd>();
        let (ready_tx, ready_rx) = watch::channel(false);
        let last_err = Arc::new(Mutex::new(None));
        let last_err_t = Arc::clone(&last_err);
        let last_err_watch = Arc::clone(&last_err);
        let stopped = Arc::new(AtomicBool::new(false));
        let stopped_t = Arc::clone(&stopped);

        let host = host.to_string();
        let username = username.to_string();
        let password = password.to_string();
        let domain = domain.map(str::to_string);

        let join = std::thread::Builder::new()
            .name("botask-rdp-live".into())
            .spawn(move || {
                if let Err(e) = session_thread(host, username, password, domain, cmd_rx, ready_tx.clone(), last_err_t, stopped_t)
                {
                    let _ = ready_tx.send(false);
                    *last_err_watch.lock().unwrap_or_else(|e| e.into_inner()) = Some(e);
                }
            })
            .map_err(|e| format!("spawn RDP thread: {e}"))?;

        let deadline = Instant::now() + Duration::from_secs(45);
        let ready = ready_rx;
        loop {
            if *ready.borrow() {
                break;
            }
            if let Some(e) = last_err.lock().ok().and_then(|g| g.clone()) {
                let _ = join.join();
                return Err(e);
            }
            if Instant::now() > deadline {
                stopped.store(true, Ordering::SeqCst);
                let _ = cmd_tx.send(Cmd::Stop);
                let _ = join.join();
                return Err("หมดเวลารอ IronRDP เชื่อมต่อ (45 วินาที)".into());
            }
            std::thread::sleep(Duration::from_millis(100));
            let _ = ready.has_changed();
        }

        let _ = last_err;
        Ok(Self {
            cmd_tx,
            ready,
            join: Some(join),
            stopped,
        })
    }

    pub fn run_command(&self, command: &str, timeout_ms: u64) -> Result<CommandResult, String> {
        if !*self.ready.borrow() {
            return Err("เซสชัน RDP ยังไม่พร้อม".into());
        }
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(Cmd::Run {
                command: command.to_string(),
                timeout_ms,
                reply: tx,
            })
            .map_err(|_| "เซสชัน RDP หลุดแล้ว".to_string())?;
        rx.blocking_recv().map_err(|_| "เซสชัน RDP หลุดขณะรันคำสั่ง".to_string())?
    }

    pub fn stop(mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        let _ = self.cmd_tx.send(Cmd::Stop);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

impl Drop for LiveSession {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        let _ = self.cmd_tx.send(Cmd::Stop);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn session_thread(
    host: String,
    username: String,
    password: String,
    domain: Option<String>,
    cmd_rx: std::sync::mpsc::Receiver<Cmd>,
    ready_tx: watch::Sender<bool>,
    last_err: Arc<Mutex<Option<String>>>,
    stopped: Arc<AtomicBool>,
) -> Result<(), String> {
    let dest = Destination::new(&host).map_err(|e| format!("ที่อยู่ RDP ไม่ถูกต้อง: {e}"))?;
    let mut builder = ConfigBuilder::new()
        .with_destination(dest)
        .with_username(username)
        .with_password(password)
        .with_desktop_width(1280)
        .with_desktop_height(720)
        .with_autologon(true)
        .with_clipboard(ClipboardType::Enable);
    if let Some(d) = domain.filter(|d| !d.is_empty()) {
        builder = builder.with_domain(d);
    }
    let config = builder.build().map_err(|e| format!("config RDP: {e}"))?;

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("tokio: {e}"))?;
    let local = tokio::task::LocalSet::new();

    local.block_on(&rt, async move {
        let (out_tx, mut out_rx) = mpsc::channel::<RdpOutputEvent>(64);
        let client = RdpClient::new(config, out_tx);
        let input = client.input_sender();

        let run = tokio::task::spawn_local(client.run());
        let pump = tokio::task::spawn_local(async {
            loop {
                pump_win_messages();
                tokio::time::sleep(Duration::from_millis(8)).await;
            }
        });

        let connected = loop {
            tokio::select! {
                ev = out_rx.recv() => match ev {
                    Some(RdpOutputEvent::Image { .. }) => break true,
                    Some(RdpOutputEvent::ConnectionFailure(e)) => {
                        set_err(&last_err, format!("เชื่อมต่อ RDP ไม่สำเร็จ: {e}"));
                        break false;
                    }
                    Some(RdpOutputEvent::Terminated(r)) => {
                        set_err(&last_err, format!("เซสชันจบก่อนพร้อม: {r:?}"));
                        break false;
                    }
                    Some(_) => {}
                    None => {
                        set_err(&last_err, "ช่อง output ปิด".into());
                        break false;
                    }
                },
                _ = tokio::time::sleep(Duration::from_secs(45)) => {
                    set_err(&last_err, "หมดเวลารอ framebuffer".into());
                    break false;
                }
            }
        };

        if !connected {
            let _ = input.send(RdpInputEvent::Close);
            pump.abort();
            let _ = run.await;
            return;
        }
        let _ = ready_tx.send(true);
        tokio::time::sleep(Duration::from_secs(2)).await;

        let mut db = InputDatabase::new();
        loop {
            if stopped.load(Ordering::SeqCst) {
                break;
            }
            while let Ok(ev) = out_rx.try_recv() {
                match ev {
                    RdpOutputEvent::ConnectionFailure(e) => {
                        set_err(&last_err, format!("เซสชันหลุด: {e}"));
                    }
                    RdpOutputEvent::Terminated(Err(e)) => {
                        set_err(&last_err, format!("เซสชันหลุด: {e}"));
                    }
                    RdpOutputEvent::Terminated(Ok(_)) => {}
                    _ => {}
                }
            }

            match cmd_rx.recv_timeout(Duration::from_millis(50)) {
                Ok(Cmd::Stop) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    pump_win_messages();
                    tokio::task::yield_now().await;
                }
                Ok(Cmd::Run {
                    command,
                    timeout_ms,
                    reply,
                }) => {
                    let r = run_one(&input, &mut db, &command, timeout_ms).await;
                    let _ = reply.send(r);
                }
            }
        }

        let _ = input.send(RdpInputEvent::Close);
        pump.abort();
        let _ = run.await;
    });

    Ok(())
}

fn set_err(last_err: &Arc<Mutex<Option<String>>>, msg: String) {
    *last_err.lock().unwrap_or_else(|e| e.into_inner()) = Some(msg);
}

async fn run_one(
    input: &mpsc::UnboundedSender<RdpInputEvent>,
    db: &mut InputDatabase,
    command: &str,
    timeout_ms: u64,
) -> Result<CommandResult, String> {
    let marker = MarkerId::new();
    let script = wrap_command(command, &marker);

    set_clipboard(&script)?;
    tokio::time::sleep(Duration::from_millis(600)).await;

    chord(input, db, &[LWIN], KEY_R).await?;
    tokio::time::sleep(Duration::from_millis(400)).await;
    type_unicode(input, db, "powershell").await?;
    tap(input, db, ENTER).await?;
    tokio::time::sleep(Duration::from_millis(1800)).await;
    chord(input, db, &[LCTRL], KEY_V).await?;
    tokio::time::sleep(Duration::from_millis(200)).await;
    tap(input, db, ENTER).await?;

    let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(5_000));
    loop {
        pump_win_messages();
        if let Ok(text) = get_clipboard() {
            if text.contains(&marker.start_token()) && text.contains(&marker.end_token()) {
                return parse_clipboard(&text, &marker).map_err(|e| e.to_string());
            }
        }
        if Instant::now() > deadline {
            return Err("หมดเวลารอผลจากคลิปบอร์ด (marker)".into());
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

async fn chord(
    input: &mpsc::UnboundedSender<RdpInputEvent>,
    db: &mut InputDatabase,
    mods: &[u16],
    key: u16,
) -> Result<(), String> {
    let mut ops = Vec::new();
    for m in mods {
        ops.push(Operation::KeyPressed(Scancode::from_u16(*m)));
    }
    ops.push(Operation::KeyPressed(Scancode::from_u16(key)));
    ops.push(Operation::KeyReleased(Scancode::from_u16(key)));
    for m in mods.iter().rev() {
        ops.push(Operation::KeyReleased(Scancode::from_u16(*m)));
    }
    send(input, db, ops)?;
    tokio::time::sleep(Duration::from_millis(80)).await;
    Ok(())
}

async fn tap(input: &mpsc::UnboundedSender<RdpInputEvent>, db: &mut InputDatabase, key: u16) -> Result<(), String> {
    send(
        input,
        db,
        vec![
            Operation::KeyPressed(Scancode::from_u16(key)),
            Operation::KeyReleased(Scancode::from_u16(key)),
        ],
    )?;
    tokio::time::sleep(Duration::from_millis(60)).await;
    Ok(())
}

async fn type_unicode(
    input: &mpsc::UnboundedSender<RdpInputEvent>,
    db: &mut InputDatabase,
    text: &str,
) -> Result<(), String> {
    for ch in text.chars() {
        send(
            input,
            db,
            vec![Operation::UnicodeKeyPressed(ch), Operation::UnicodeKeyReleased(ch)],
        )?;
        tokio::time::sleep(Duration::from_millis(12)).await;
    }
    Ok(())
}

fn send(
    input: &mpsc::UnboundedSender<RdpInputEvent>,
    db: &mut InputDatabase,
    ops: Vec<Operation>,
) -> Result<(), String> {
    let events = db.apply(ops);
    if events.is_empty() {
        return Ok(());
    }
    input
        .send(RdpInputEvent::FastPath(events))
        .map_err(|_| "ส่ง input ไปเซสชัน RDP ไม่ได้".to_string())
}

fn set_clipboard(text: &str) -> Result<(), String> {
    clipboard_win::set_clipboard_string(text).map_err(|e| format!("ตั้งคลิปบอร์ดไม่ได้: {e}"))
}

fn get_clipboard() -> Result<String, String> {
    clipboard_win::get_clipboard_string().map_err(|e| format!("อ่านคลิปบอร์ดไม่ได้: {e}"))
}

fn pump_win_messages() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE,
        };
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
