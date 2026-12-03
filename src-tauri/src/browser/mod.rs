//! The bot's own Chrome: `--user-data-dir=%APPDATA%\BotAsk\chrome-profile`, remote debugging on
//! 127.0.0.1 with a random port (`--remote-debugging-port=0` → `DevToolsActivePort`), fully
//! separate from the user's Chrome. The page is read as a compact accessibility tree
//! (`[ref=41] textbox "เขียนคำตอบ…"`, ref = backendDOMNodeId); later rounds send only what changed.

pub mod cdp;

use crate::state::{emit, state};
use ask_core::{AppError, AppResult};
use cdp::Cdp;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tauri::AppHandle;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserView {
    pub running: bool,
    pub url: String,
    pub title: String,
    pub tree: String,
    pub highlight: Option<i64>,
    pub next: String,
    pub tabs: usize,
}

pub struct Browser {
    pub cdp: Arc<Cdp>,
    pub session: String,
    pub target_id: String,
    /// last snapshot lines per target (for deltas)
    last: HashMap<String, (String, Vec<String>)>,
    /// backend node id → (role, name) from the last snapshot
    pub nodes: HashMap<i64, (String, String)>,
    /// last text typed per ref (shown on the approval card of a send button)
    pub typed: Option<(i64, String)>,
    /// OS pid of the Chrome process we spawned (None if we attached to an already-running one)
    pub root_pid: Option<u32>,
}

pub fn find_chrome() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        use winreg::enums::*;
        use winreg::RegKey;
        for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
            if let Ok(k) = RegKey::predef(hive).open_subkey(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\chrome.exe") {
                if let Ok(v) = k.get_value::<String, _>("") {
                    let p = PathBuf::from(v.trim_matches('"'));
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
        }
    }
    let mut c: Vec<PathBuf> = vec![];
    for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Ok(b) = std::env::var(var) {
            c.push(Path::new(&b).join(r"Google\Chrome\Application\chrome.exe"));
        }
    }
    // Chromium-based Edge as a fallback (same DevTools protocol)
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Ok(b) = std::env::var(var) {
            c.push(Path::new(&b).join(r"Microsoft\Edge\Application\msedge.exe"));
        }
    }
    c.into_iter().find(|p| p.is_file())
}

fn read_port_file(profile: &Path) -> Option<(u16, String)> {
    let s = std::fs::read_to_string(profile.join("DevToolsActivePort")).ok()?;
    let mut l = s.lines();
    let port: u16 = l.next()?.trim().parse().ok()?;
    let path = l.next()?.trim().to_string();
    Some((port, path))
}

impl Browser {
    /// Connect to the bot's Chrome, launching it if needed.
    pub async fn launch(profile: &Path) -> AppResult<Browser> {
        // reuse a running bot Chrome
        if let Some((port, path)) = read_port_file(profile) {
            if let Ok(cdp) = Cdp::connect(&format!("ws://127.0.0.1:{port}{path}")).await {
                return Self::attach(cdp).await;
            }
        }
        let chrome = find_chrome().ok_or_else(|| AppError::new("no_chrome", "ไม่พบ Google Chrome ในเครื่องนี้ — ติดตั้ง Chrome ก่อน"))?;
        let _ = std::fs::remove_file(profile.join("DevToolsActivePort"));
        std::fs::create_dir_all(profile)?;
        // Start minimized: bot work stays in the background until the user asks to see the window.
        // Closing BotAsk kills this Chrome (see `shutdown_bot_chrome`).
        let child = std::process::Command::new(&chrome)
            .arg(format!("--user-data-dir={}", profile.display()))
            .args([
                "--remote-debugging-port=0",
                "--remote-debugging-address=127.0.0.1",
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-sync",
                "--disable-background-networking",
                "--disable-features=Translate,OptimizationHints,MediaRouter",
                "--start-minimized",
                "about:blank",
            ])
            .spawn()
            .map_err(|e| AppError::new("chrome", format!("เปิด Chrome ไม่ได้: {e}")))?;
        let root_pid = child.id();
        for _ in 0..60 {
            tokio::time::sleep(Duration::from_millis(250)).await;
            if let Some((port, path)) = read_port_file(profile) {
                let cdp = Cdp::connect(&format!("ws://127.0.0.1:{port}{path}")).await?;
                let mut b = Self::attach(cdp).await?;
                b.root_pid = Some(root_pid);
                let _ = b.set_visible(false).await; // ensure minimized even if --start-minimized was ignored
                return Ok(b);
            }
        }
        let _ = kill_pid_tree(root_pid);
        Err(AppError::new("chrome", "Chrome ไม่เปิด DevTools ภายใน 15 วินาที"))
    }

    async fn attach(cdp: Arc<Cdp>) -> AppResult<Browser> {
        let targets = cdp.call(None, "Target.getTargets", json!({})).await?;
        let page = targets["targetInfos"]
            .as_array()
            .and_then(|a| a.iter().find(|t| t["type"] == "page" && !t["url"].as_str().unwrap_or("").starts_with("devtools://")))
            .and_then(|t| t["targetId"].as_str().map(str::to_string));
        let target_id = match page {
            Some(t) => t,
            None => cdp.call(None, "Target.createTarget", json!({"url": "about:blank"})).await?["targetId"].as_str().unwrap_or_default().to_string(),
        };
        let mut b = Browser {
            cdp,
            session: String::new(),
            target_id: String::new(),
            last: HashMap::new(),
            nodes: HashMap::new(),
            typed: None,
            root_pid: None,
        };
        b.switch_to(&target_id).await?;
        Ok(b)
    }

    /// Show (`true`) or minimize to background (`false`) the bot Chrome window via CDP.
    pub async fn set_visible(&self, visible: bool) -> AppResult<()> {
        let w = self
            .cdp
            .call(None, "Browser.getWindowForTarget", json!({"targetId": self.target_id}))
            .await?;
        let window_id = w.get("windowId").and_then(|v| v.as_i64()).ok_or_else(|| AppError::new("chrome", "ไม่พบหน้าต่าง Chrome"))?;
        let state = if visible { "normal" } else { "minimized" };
        self.cdp
            .call(None, "Browser.setWindowBounds", json!({"windowId": window_id, "bounds": {"windowState": state}}))
            .await?;
        if visible {
            let _ = self.cdp.call(None, "Target.activateTarget", json!({"targetId": self.target_id})).await;
            let _ = self.send("Page.bringToFront", json!({})).await;
        }
        Ok(())
    }

    pub async fn switch_to(&mut self, target_id: &str) -> AppResult<()> {
        let r = self.cdp.call(None, "Target.attachToTarget", json!({"targetId": target_id, "flatten": true})).await?;
        self.session = r["sessionId"].as_str().unwrap_or_default().to_string();
        self.target_id = target_id.to_string();
        let _ = self.cdp.call(None, "Target.activateTarget", json!({"targetId": target_id})).await;
        for m in ["Page.enable", "DOM.enable", "Runtime.enable", "Accessibility.enable"] {
            let _ = self.send(m, json!({})).await;
        }
        self.nodes.clear();
        self.typed = None;
        Ok(())
    }

    pub async fn send(&self, method: &str, params: Value) -> AppResult<Value> {
        self.cdp.call(Some(&self.session), method, params).await
    }

    pub async fn eval(&self, expr: &str) -> AppResult<Value> {
        let r = self.send("Runtime.evaluate", json!({"expression": expr, "returnByValue": true, "awaitPromise": true})).await?;
        if let Some(ex) = r.get("exceptionDetails") {
            return Err(AppError::new("js", ex["text"].as_str().unwrap_or("script error").to_string()));
        }
        Ok(r["result"]["value"].clone())
    }

    pub async fn url_title(&self) -> (String, String) {
        let v = self.eval("JSON.stringify([location.href, document.title])").await.ok();
        let parsed: Option<Vec<String>> = v.and_then(|v| v.as_str().and_then(|s| serde_json::from_str(s).ok()));
        match parsed {
            Some(p) if p.len() == 2 => (p[0].clone(), p[1].clone()),
            _ => (String::new(), String::new()),
        }
    }

    /// Wait until the document is loaded (or timeout).
    pub async fn wait_loaded(&self, max: Duration) {
        let start = std::time::Instant::now();
        tokio::time::sleep(Duration::from_millis(300)).await;
        while start.elapsed() < max {
            if let Ok(v) = self.eval("document.readyState").await {
                if v == "complete" {
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        // let client-side rendering settle a little
        tokio::time::sleep(Duration::from_millis(500)).await;
    }

    pub async fn navigate(&mut self, url: &str) -> AppResult<()> {
        let r = self.send("Page.navigate", json!({"url": url})).await?;
        if let Some(e) = r.get("errorText").and_then(Value::as_str) {
            if !e.is_empty() {
                return Err(AppError::new("navigate", format!("เปิด {url} ไม่ได้: {e}")));
            }
        }
        self.wait_loaded(Duration::from_secs(20)).await;
        self.nodes.clear();
        Ok(())
    }

    /// Compact accessibility tree. `full=false` → only lines that changed since last time.
    /// The full text of the last snapshot (for the "คอมของบอท" panel).
    pub fn last_full(&self) -> String {
        self.last.get(&self.target_id).map(|(_, l)| l.join("
")).unwrap_or_default()
    }

    pub async fn snapshot(&mut self, full: bool) -> AppResult<String> {
        let r = self.send("Accessibility.getFullAXTree", json!({})).await?;
        let nodes = r["nodes"].as_array().cloned().unwrap_or_default();
        let (lines, map) = compact_tree(&nodes);
        self.nodes = map;
        let (url, title) = self.url_title().await;
        let key = self.target_id.clone();
        let header = format!("หน้า: {title}\nURL: {url}\n");
        let prev = self.last.insert(key, (url.clone(), lines.clone()));
        if !full {
            if let Some((purl, plines)) = prev {
                if purl == url && !plines.is_empty() {
                    let delta = delta_lines(&plines, &lines);
                    if delta.is_empty() {
                        return Ok(format!("{header}(หน้าเหมือนรอบก่อน ไม่มีอะไรเปลี่ยน)"));
                    }
                    if delta.len() * 10 < lines.len() * 6 {
                        return Ok(format!("{header}ส่วนที่เปลี่ยนจากรอบก่อน (+ เพิ่ม, − หายไป) — ref เดิมยังใช้ได้:\n{}", delta.join("\n")));
                    }
                }
            }
        }
        Ok(format!("{header}{}", lines.join("\n")))
    }

    pub async fn resolve(&self, backend: i64) -> AppResult<String> {
        let r = self.send("DOM.resolveNode", json!({"backendNodeId": backend})).await.map_err(|_| stale(backend))?;
        r["object"]["objectId"].as_str().map(str::to_string).ok_or_else(|| stale(backend))
    }

    pub async fn call_on(&self, backend: i64, func: &str, args: Vec<Value>) -> AppResult<Value> {
        let oid = self.resolve(backend).await?;
        let a: Vec<Value> = args.into_iter().map(|v| json!({"value": v})).collect();
        let r = self.send("Runtime.callFunctionOn", json!({"objectId": oid, "functionDeclaration": func, "arguments": a, "returnByValue": true, "awaitPromise": true})).await?;
        Ok(r["result"]["value"].clone())
    }

    pub async fn click(&self, backend: i64) -> AppResult<()> {
        let _ = self.send("DOM.scrollIntoViewIfNeeded", json!({"backendNodeId": backend})).await;
        let center = match self.send("DOM.getBoxModel", json!({"backendNodeId": backend})).await {
            Ok(b) => b["model"]["content"].as_array().filter(|q| q.len() >= 8).map(|q| {
                let f = |i: usize| q[i].as_f64().unwrap_or(0.0);
                ((f(0) + f(2) + f(4) + f(6)) / 4.0, (f(1) + f(3) + f(5) + f(7)) / 4.0)
            }),
            Err(_) => None,
        };
        match center {
            Some((x, y)) => {
                for (t, n) in [("mouseMoved", 0), ("mousePressed", 1), ("mouseReleased", 1)] {
                    self.send("Input.dispatchMouseEvent", json!({"type": t, "x": x, "y": y, "button": "left", "clickCount": n})).await?;
                }
            }
            None => {
                self.call_on(backend, "function(){this.click();}", vec![]).await?;
            }
        }
        Ok(())
    }

    pub async fn type_text(&mut self, backend: i64, text: &str, clear: bool) -> AppResult<()> {
        self.send("DOM.focus", json!({"backendNodeId": backend})).await.map_err(|_| stale(backend))?;
        if clear {
            self.call_on(
                backend,
                "function(){if('value' in this){this.value='';this.dispatchEvent(new Event('input',{bubbles:true}));}else if(this.isContentEditable){this.textContent='';}}",
                vec![],
            )
            .await?;
        }
        self.send("Input.insertText", json!({"text": text})).await?;
        self.typed = Some((backend, text.to_string()));
        Ok(())
    }

    pub async fn press(&self, key: &str) -> AppResult<()> {
        let mut mods = 0;
        let mut k = key.trim().to_string();
        for (p, m) in [("Ctrl+", 2), ("Control+", 2), ("Alt+", 1), ("Shift+", 8)] {
            if let Some(rest) = k.strip_prefix(p) {
                mods |= m;
                k = rest.to_string();
            }
        }
        let (code, vk, text): (&str, i64, &str) = match k.as_str() {
            "Enter" => ("Enter", 13, "\r"),
            "Tab" => ("Tab", 9, ""),
            "Escape" | "Esc" => ("Escape", 27, ""),
            "Backspace" => ("Backspace", 8, ""),
            "Delete" => ("Delete", 46, ""),
            "ArrowUp" => ("ArrowUp", 38, ""),
            "ArrowDown" => ("ArrowDown", 40, ""),
            "ArrowLeft" => ("ArrowLeft", 37, ""),
            "ArrowRight" => ("ArrowRight", 39, ""),
            "PageDown" => ("PageDown", 34, ""),
            "PageUp" => ("PageUp", 33, ""),
            "Home" => ("Home", 36, ""),
            "End" => ("End", 35, ""),
            "Space" | " " => ("Space", 32, " "),
            s if s.chars().count() == 1 => {
                let c = s.chars().next().unwrap_or('a').to_ascii_uppercase();
                let vk = c as i64;
                let r = self.key_event(&k, &format!("Key{c}"), vk, if mods & 2 != 0 { "" } else { s }, mods).await;
                return r;
            }
            other => return Err(AppError::new("press", format!("ไม่รู้จักปุ่ม {other} (ใช้ Enter, Tab, Escape, ArrowDown, Ctrl+A …)"))),
        };
        self.key_event(&k, code, vk, text, mods).await
    }

    async fn key_event(&self, key: &str, code: &str, vk: i64, text: &str, mods: i64) -> AppResult<()> {
        let mut down = json!({"type": if text.is_empty() { "rawKeyDown" } else { "keyDown" }, "key": key, "code": code, "windowsVirtualKeyCode": vk, "modifiers": mods});
        if !text.is_empty() {
            down["text"] = json!(text);
        }
        self.send("Input.dispatchKeyEvent", down).await?;
        self.send("Input.dispatchKeyEvent", json!({"type": "keyUp", "key": key, "code": code, "windowsVirtualKeyCode": vk, "modifiers": mods})).await?;
        Ok(())
    }

    pub async fn tabs(&self) -> AppResult<Vec<(String, String, String)>> {
        let t = self.cdp.call(None, "Target.getTargets", json!({})).await?;
        Ok(t["targetInfos"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter(|t| t["type"] == "page" && !t["url"].as_str().unwrap_or("").starts_with("devtools://"))
                    .map(|t| (t["targetId"].as_str().unwrap_or("").to_string(), t["title"].as_str().unwrap_or("").to_string(), t["url"].as_str().unwrap_or("").to_string()))
                    .collect()
            })
            .unwrap_or_default())
    }

    /// Cookies of the bot profile (browser-wide). Values stay in memory, never stored or logged.
    pub async fn cookies(&self) -> AppResult<Vec<Value>> {
        let r = self.cdp.call(None, "Storage.getCookies", json!({})).await?;
        Ok(r["cookies"].as_array().cloned().unwrap_or_default())
    }
}

fn stale(r: i64) -> AppError {
    AppError::new("stale_ref", format!("ไม่พบ ref={r} บนหน้านี้แล้ว (หน้าเปลี่ยน) — เรียก snapshot ใหม่แล้วใช้ ref ล่าสุด"))
}

const INTERACTIVE: &[&str] = &[
    "button", "link", "textbox", "searchbox", "combobox", "checkbox", "radio", "switch", "menuitem", "menuitemcheckbox", "menuitemradio", "tab", "option", "listbox", "slider",
    "spinbutton", "treeitem", "textfield",
];
const GROUPS: &[&str] = &["article", "dialog", "alertdialog", "form", "region", "navigation", "main", "banner", "complementary", "table", "row", "listitem"];
const MAX_LINES: usize = 700;

fn prop(n: &Value, name: &str) -> Option<Value> {
    n["properties"].as_array()?.iter().find(|p| p["name"] == name).map(|p| p["value"]["value"].clone())
}

/// AX nodes → indented lines + ref map.
pub fn compact_tree(nodes: &[Value]) -> (Vec<String>, HashMap<i64, (String, String)>) {
    let by_id: HashMap<&str, &Value> = nodes.iter().filter_map(|n| n["nodeId"].as_str().map(|id| (id, n))).collect();
    let root = nodes.iter().find(|n| n.get("parentId").is_none()).or(nodes.first());
    let mut lines = Vec::new();
    let mut refs = HashMap::new();
    let Some(root) = root else { return (lines, refs) };
    let mut stack: Vec<(&Value, usize, String)> = vec![(root, 0, String::new())];
    let mut truncated = false;
    while let Some((n, depth, parent_name)) = stack.pop() {
        if lines.len() >= MAX_LINES {
            truncated = true;
            break;
        }
        let ignored = n["ignored"].as_bool().unwrap_or(false);
        let role = n["role"]["value"].as_str().unwrap_or("").to_string();
        let name = n["name"]["value"].as_str().unwrap_or("").trim().replace('\n', " ");
        let name: String = name.chars().take(140).collect();
        let backend = n["backendDOMNodeId"].as_i64();
        let mut next_depth = depth;
        let mut my_name = parent_name.clone();
        if !ignored {
            let pad = " ".repeat(depth.min(12));
            if INTERACTIVE.contains(&role.as_str()) {
                if let Some(b) = backend {
                    let mut extra = String::new();
                    if let Some(v) = prop(n, "checked").filter(|v| v.as_str().map(|s| s != "false").unwrap_or(v.as_bool().unwrap_or(false))) {
                        extra.push_str(&format!(" [checked={v}]"));
                    }
                    if prop(n, "disabled").and_then(|v| v.as_bool()).unwrap_or(false) {
                        extra.push_str(" [disabled]");
                    }
                    if let Some(v) = n["value"]["value"].as_str().filter(|v| !v.is_empty()) {
                        let v: String = v.chars().take(80).collect();
                        extra.push_str(&format!(" value=\"{v}\""));
                    }
                    lines.push(format!("{pad}[ref={b}] {role} \"{name}\"{extra}"));
                    refs.insert(b, (role.clone(), name.clone()));
                    next_depth = depth + 1;
                    my_name = name.clone();
                }
            } else if role == "heading" && !name.is_empty() {
                let level = prop(n, "level").and_then(|v| v.as_i64()).map(|l| format!(" level={l}")).unwrap_or_default();
                lines.push(format!("{pad}heading \"{name}\"{level}"));
                next_depth = depth + 1;
                my_name = name.clone();
            } else if GROUPS.contains(&role.as_str()) && !name.is_empty() {
                lines.push(format!("{pad}{role} \"{name}\""));
                next_depth = depth + 1;
                my_name = name.clone();
            } else if (role == "StaticText" || role == "text") && name.chars().count() >= 2 && !parent_name.contains(&name) {
                lines.push(format!("{pad}text \"{name}\""));
            } else if role == "image" && !name.is_empty() {
                lines.push(format!("{pad}img \"{name}\""));
            }
        }
        if let Some(kids) = n["childIds"].as_array() {
            for k in kids.iter().rev() {
                if let Some(c) = k.as_str().and_then(|id| by_id.get(id)) {
                    stack.push((c, next_depth, my_name.clone()));
                }
            }
        }
    }
    if truncated {
        lines.push(format!("… (หน้ายาวเกิน {MAX_LINES} บรรทัด — ใช้ get_text หรือ scroll แล้ว snapshot ใหม่)"));
    }
    (lines, refs)
}

fn delta_lines(old: &[String], new: &[String]) -> Vec<String> {
    use similar::{ChangeTag, TextDiff};
    let a = old.join("\n");
    let b = new.join("\n");
    let d = TextDiff::from_lines(&a, &b);
    d.iter_all_changes()
        .filter_map(|c| match c.tag() {
            ChangeTag::Insert => Some(format!("+ {}", c.value().trim_end())),
            ChangeTag::Delete => Some(format!("− {}", c.value().trim_end())),
            ChangeTag::Equal => None,
        })
        .collect()
}

/// Buttons whose names mean sending / posting / paying / deleting → always external.
pub fn is_send_like(name: &str) -> bool {
    let n = name.to_lowercase();
    const TH: &[&str] = &["ส่ง", "โพสต์", "ตอบกลับ", "ยืนยัน", "ซื้อ", "ชำระ", "ลบ", "เผยแพร่", "จ่าย", "แชร์", "สั่งซื้อ", "โอนเงิน"];
    if TH.iter().any(|w| n.contains(w)) {
        return true;
    }
    let re = regex::Regex::new(r"\b(send|post|submit|buy|pay|delete|reply|publish|confirm|checkout|purchase|remove|share|tweet|order)\b").unwrap();
    re.is_match(&n)
}

pub fn host_of(url: &str) -> Option<String> {
    let u = url::Url::parse(url).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    u.host_str().map(|h| h.to_lowercase())
}

pub fn domain_matches(host: &str, domain: &str) -> bool {
    let d = domain.trim().trim_start_matches("*.").trim_start_matches('.').to_lowercase();
    !d.is_empty() && (host == d || host.ends_with(&format!(".{d}")))
}

/// Push the panel view to the UI.
pub fn publish_view(app: &AppHandle, f: impl FnOnce(&mut BrowserView)) {
    let st = state(app);
    let v = {
        let mut v = st.browser_view.lock();
        f(&mut v);
        v.clone()
    };
    emit(app, "browser-view", v);
}

/// Connect or relaunch the bot Chrome (always starts minimized). Marks it as wanted
/// until BotAsk exits so closing the window just brings a background instance back.
pub async fn ensure_browser(app: &AppHandle) -> AppResult<()> {
    let st = state(app);
    st.chrome_wanted.store(true, Ordering::SeqCst);
    spawn_chrome_keeper(app.clone());
    let mut g = st.browser.lock().await;
    if !g.as_ref().map(|b| !b.cdp.is_closed()).unwrap_or(false) {
        *g = Some(Browser::launch(&st.chrome_profile_dir()).await?);
    }
    Ok(())
}

fn spawn_chrome_keeper(app: AppHandle) {
    let st = state(&app);
    if st
        .chrome_keeper_started
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let st = state(&app);
            if !st.chrome_wanted.load(Ordering::SeqCst) {
                continue;
            }
            let need = {
                let g = st.browser.lock().await;
                !g.as_ref().map(|b| !b.cdp.is_closed()).unwrap_or(false)
            };
            if !need {
                continue;
            }
            // User closed the Chrome window — bring it back minimized so CDP work continues.
            match Browser::launch(&st.chrome_profile_dir()).await {
                Ok(b) => {
                    if !st.chrome_wanted.load(Ordering::SeqCst) {
                        if let Some(pid) = b.root_pid {
                            kill_pid_tree(pid);
                        }
                        continue;
                    }
                    *st.browser.lock().await = Some(b);
                    publish_view(&app, |v| {
                        v.running = true;
                    });
                }
                Err(_) => {
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            }
        }
    });
}

fn kill_pid_tree(pid: u32) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(0x0800_0000)
            .status();
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
    }
}

/// Kill every Chrome process whose command line points at our bot profile.
fn kill_chrome_with_profile(profile: &Path) {
    let needle = profile.to_string_lossy().replace('/', "\\");
    if needle.is_empty() {
        return;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Escape single quotes for PowerShell
        let n = needle.replace('\'', "''");
        let script = format!(
            "Get-CimInstance Win32_Process -Filter \"Name='chrome.exe'\" | \
             Where-Object {{ $_.CommandLine -and $_.CommandLine -like '*{n}*' }} | \
             ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }}"
        );
        let _ = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .creation_flags(0x0800_0000)
            .status();
    }
    #[cfg(not(windows))]
    {
        let _ = needle;
    }
}

/// Drop the CDP handle and stop the bot's Chrome. Called when BotAsk exits.
pub fn shutdown_bot_chrome(app: &AppHandle) {
    let st = state(app);
    st.chrome_wanted.store(false, Ordering::SeqCst);
    let profile = st.chrome_profile_dir();
    let pid = match st.browser.try_lock() {
        Ok(mut g) => {
            let pid = g.as_ref().and_then(|b| b.root_pid);
            *g = None;
            pid
        }
        Err(_) => None,
    };
    if let Some(pid) = pid {
        kill_pid_tree(pid);
    }
    kill_chrome_with_profile(&profile);
    publish_view(app, |v| {
        v.running = false;
        v.url.clear();
        v.title.clear();
        v.tree.clear();
        v.next.clear();
        v.tabs = 0;
        v.highlight = None;
    });
}

// ---------------------------------------------------------------- Connect: logged-in sites

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteStatus {
    pub name: String,
    pub domains: Vec<String>,
    pub bots: Vec<String>,
    /// ok | expired | none
    pub status: String,
}

/// (host, expires_unix_secs or None for session, persistent)
fn cookie_hosts_from_db(profile: &Path) -> Vec<(String, Option<i64>)> {
    let src = profile.join("Default").join("Network").join("Cookies");
    if !src.is_file() {
        return vec![];
    }
    // read a copy: Chrome keeps the live file locked
    let tmp = std::env::temp_dir().join(format!("botask-cookies-{}.db", uuid::Uuid::new_v4().simple()));
    if std::fs::copy(&src, &tmp).is_err() {
        return vec![];
    }
    let out = (|| -> rusqlite::Result<Vec<(String, Option<i64>)>> {
        let c = rusqlite::Connection::open_with_flags(&tmp, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut s = c.prepare("SELECT host_key, expires_utc, has_expires FROM cookies")?;
        let v = s
            .query_map([], |r| {
                let host: String = r.get(0)?;
                let exp: i64 = r.get(1)?;
                let has: i64 = r.get(2)?;
                // Chrome time: microseconds since 1601-01-01
                let unix = if has != 0 && exp > 0 { Some(exp / 1_000_000 - 11_644_473_600) } else { None };
                Ok((host.trim_start_matches('.').to_lowercase(), unix))
            })?
            .flatten()
            .collect();
        Ok(v)
    })()
    .unwrap_or_default();
    let _ = std::fs::remove_file(&tmp);
    out
}

pub async fn site_statuses(app: &AppHandle) -> Vec<SiteStatus> {
    let st = state(app);
    let sites = st.settings.read().web_sites.clone();
    let live: Option<Vec<(String, Option<i64>)>> = {
        let b = st.browser.lock().await;
        match b.as_ref() {
            Some(b) if !b.cdp.is_closed() => b.cookies().await.ok().map(|cs| {
                cs.iter()
                    .map(|c| {
                        let host = c["domain"].as_str().unwrap_or("").trim_start_matches('.').to_lowercase();
                        let exp = c["expires"].as_f64().filter(|e| *e > 0.0).map(|e| e as i64);
                        (host, exp)
                    })
                    .collect()
            }),
            _ => None,
        }
    };
    let running = live.is_some();
    let cookies = match live {
        Some(c) => c,
        None => {
            let p = st.chrome_profile_dir();
            tokio::task::spawn_blocking(move || cookie_hosts_from_db(&p)).await.unwrap_or_default()
        }
    };
    let now = chrono::Utc::now().timestamp();
    sites
        .into_iter()
        .map(|s| {
            let mine: Vec<&(String, Option<i64>)> = cookies.iter().filter(|(h, _)| s.domains.iter().any(|d| domain_matches(h, d))).collect();
            let valid = mine.iter().any(|(_, e)| match e {
                Some(e) => *e > now,
                None => running,
            });
            let status = if valid {
                "ok"
            } else if mine.is_empty() {
                "none"
            } else {
                "expired"
            };
            SiteStatus { name: s.name, domains: s.domains, bots: s.bots, status: status.into() }
        })
        .collect()
}

/// Delete the cookies of these domains from the bot profile.
pub async fn logout(app: &AppHandle, domains: &[String]) -> AppResult<usize> {
    let st = state(app);
    let b = st.browser.lock().await;
    if let Some(b) = b.as_ref().filter(|b| !b.cdp.is_closed()) {
        let _ = b.send("Network.enable", json!({})).await;
        let mut n = 0;
        for c in b.cookies().await? {
            let host = c["domain"].as_str().unwrap_or("").trim_start_matches('.').to_lowercase();
            if domains.iter().any(|d| domain_matches(&host, d)) {
                b.send("Network.deleteCookies", json!({"name": c["name"], "domain": c["domain"], "path": c["path"]})).await?;
                n += 1;
            }
        }
        return Ok(n);
    }
    drop(b);
    let db = st.chrome_profile_dir().join("Default").join("Network").join("Cookies");
    if !db.is_file() {
        return Ok(0);
    }
    let c = rusqlite::Connection::open(&db).map_err(|_| AppError::new("cookies", "ปิด Chrome ของบอทก่อน แล้วลองใหม่"))?;
    let mut n = 0;
    for d in domains {
        let d = d.trim_start_matches('.').to_lowercase();
        n += c.execute("DELETE FROM cookies WHERE lower(host_key)=?1 OR lower(host_key)=?2 OR lower(host_key) LIKE ?3", rusqlite::params![d, format!(".{d}"), format!("%.{d}")])?;
    }
    Ok(n)
}
