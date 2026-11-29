//! Minimal Chrome DevTools Protocol client over a websocket (flattened sessions).

use ask_core::{AppError, AppResult};
use futures_util::{SinkExt, StreamExt};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, mpsc, oneshot};
use tokio_tungstenite::tungstenite::Message;

/// Protocol events (page loads, dialogs …) for tools that want to wait on them.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct CdpEvent {
    pub session: Option<String>,
    pub method: String,
    pub params: Value,
}

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>>;

pub struct Cdp {
    tx: mpsc::UnboundedSender<Message>,
    pending: Pending,
    next: AtomicU64,
    #[allow(dead_code)]
    pub events: broadcast::Sender<CdpEvent>,
    pub closed: Arc<AtomicBool>,
}

impl Cdp {
    pub async fn connect(ws_url: &str) -> AppResult<Arc<Cdp>> {
        if !ws_url.starts_with("ws://127.0.0.1:") {
            return Err(AppError::new("cdp", "ต่อ DevTools ได้เฉพาะ 127.0.0.1"));
        }
        let (ws, _) = tokio_tungstenite::connect_async(ws_url).await.map_err(|e| AppError::new("cdp", format!("ต่อ Chrome ไม่ได้: {e}")))?;
        let (mut sink, mut stream) = ws.split();
        let (tx, mut rx) = mpsc::unbounded_channel::<Message>();
        let pending: Pending = Arc::new(Mutex::new(HashMap::new()));
        let (events, _) = broadcast::channel(512);
        let closed = Arc::new(AtomicBool::new(false));

        tokio::spawn(async move {
            while let Some(m) = rx.recv().await {
                if sink.send(m).await.is_err() {
                    break;
                }
            }
        });
        let p2 = pending.clone();
        let ev2 = events.clone();
        let c2 = closed.clone();
        tokio::spawn(async move {
            while let Some(Ok(msg)) = stream.next().await {
                let Message::Text(t) = msg else { continue };
                let Ok(v) = serde_json::from_str::<Value>(&t) else { continue };
                if let Some(id) = v.get("id").and_then(Value::as_u64) {
                    if let Some(tx) = p2.lock().remove(&id) {
                        let r = match v.get("error") {
                            Some(e) => Err(e.get("message").and_then(Value::as_str).unwrap_or("CDP error").to_string()),
                            None => Ok(v.get("result").cloned().unwrap_or(Value::Null)),
                        };
                        let _ = tx.send(r);
                    }
                } else if let Some(m) = v.get("method").and_then(Value::as_str) {
                    let _ = ev2.send(CdpEvent {
                        session: v.get("sessionId").and_then(Value::as_str).map(str::to_string),
                        method: m.to_string(),
                        params: v.get("params").cloned().unwrap_or(Value::Null),
                    });
                }
            }
            c2.store(true, Ordering::SeqCst);
            for (_, tx) in p2.lock().drain() {
                let _ = tx.send(Err("Chrome ถูกปิด".into()));
            }
        });
        Ok(Arc::new(Cdp { tx, pending, next: AtomicU64::new(1), events, closed }))
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    pub async fn call(&self, session: Option<&str>, method: &str, params: Value) -> AppResult<Value> {
        if self.is_closed() {
            return Err(AppError::new("cdp_closed", "Chrome ของบอทถูกปิดไปแล้ว — เปิดใหม่ด้วย browser_open"));
        }
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let mut msg = json!({"id": id, "method": method, "params": params});
        if let Some(s) = session {
            msg["sessionId"] = json!(s);
        }
        let (tx, rx) = oneshot::channel();
        self.pending.lock().insert(id, tx);
        self.tx.send(Message::Text(msg.to_string())).map_err(|_| AppError::new("cdp_closed", "Chrome ของบอทถูกปิดไปแล้ว"))?;
        match tokio::time::timeout(Duration::from_secs(30), rx).await {
            Ok(Ok(Ok(v))) => Ok(v),
            Ok(Ok(Err(e))) => Err(AppError::new("cdp", format!("{method}: {e}"))),
            Ok(Err(_)) => Err(AppError::new("cdp_closed", "Chrome ของบอทถูกปิดไปแล้ว")),
            Err(_) => {
                self.pending.lock().remove(&id);
                Err(AppError::new("cdp_timeout", format!("{method}: Chrome ไม่ตอบใน 30 วินาที")))
            }
        }
    }
}
