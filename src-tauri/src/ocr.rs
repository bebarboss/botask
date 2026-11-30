//! On-device OCR with Typhoon OCR V2 0.8B (typhoon-ai, Apache-2.0) for pages and images the
//! gateway's models can't read. Documents never leave the machine for this.
//!
//! * runner: llama.cpp's `llama-server` as a Tauri sidecar (see DECISIONS.md: mistral.rs was
//!   tried first), started on demand on 127.0.0.1, stopped after a few idle minutes
//! * model: the GGUF files from `typhoon-ai/typhoon-ocr2-0.8b-GGUF`, pinned to one revision and
//!   checked by SHA-256. Not in the installer — downloaded only after the user confirms.
//! * request: exactly the model card's prompt and settings; pages are enlarged so the long
//!   side is at least 1,600 px (the card says small Thai text reads poorly otherwise)
//! * results are cached by the image's SHA-256

use crate::db::now;
use crate::state::{emit, state};
use ask_core::{AppError, AppResult, CancellationToken};
use parking_lot::Mutex;
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

pub const REPO: &str = "typhoon-ai/typhoon-ocr2-0.8b-GGUF";
/// Pinned revision of the repo (files below were hashed at this commit).
pub const REVISION: &str = "14d8f9906dec869f21ad3f6a0a31f2a0d8c33566";

pub struct ModelFile {
    pub name: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

/// Q8_0 is the card's recommendation (same score as f16 at about half the size).
pub const FILES: [ModelFile; 2] = [
    ModelFile { name: "typhoon-ocr2-0.8b-Q8_0.gguf", size: 811_842_464, sha256: "10d111b1558a0d51aaa7350e0dc65d66fe28ae27e9a03ddc9215ecb9baed3a84" },
    ModelFile { name: "mmproj-typhoon-ocr2-0.8b-f16.gguf", size: 204_986_688, sha256: "23edf37c46101bb3931662c03d6375206b11a2b6a3dc0d61390ac9f020cd87a5" },
];

/// The card's full-page parsing prompt, exactly as written there.
pub const PROMPT: &str = "- Extract layout information from the provided PDF image.
- For each layout element, output its bbox, category, and the text content within the bbox.
- Bbox format: [x1, y1, x2, y2].
- Allowed layout categories: ['header', 'title', 'text', 'figure', 'table', 'formula', 'figure_caption', 'table_caption', 'formula_caption', 'figure_footnote', 'table_footnote', 'page_footnote', 'footer'].
- Text extraction and formatting:
  1) For 'figure', the text field must be an empty string.
  2) For 'formula', format text as LaTeX.
  3) For 'table', format text as HTML.
  4) For all other categories (e.g., text, title), format text as Markdown.
- The output text must be exactly the original text from the image, with no translation or rewriting.
- Sort all layout elements in human reading order.
- Final output must be a single JSON object.";

/// Long side at least this many pixels before OCR (from the card).
pub const MIN_LONG_SIDE: u32 = 1_600;
/// Server settings from the card: room for a 16,384-token image and a 16,384-token answer.
const CTX: &str = "40960";
const IMAGE_MAX_TOKENS: &str = "16384";
const MAX_ANSWER_TOKENS: u64 = 16_384;
/// Stop the server after this long without a request.
const IDLE: Duration = Duration::from_secs(5 * 60);

pub fn total_size() -> u64 {
    FILES.iter().map(|f| f.size).sum()
}

pub fn model_dir(app: &AppHandle) -> PathBuf {
    state(app).data_dir.join("ocr").join("typhoon-ocr2-0.8b")
}

pub fn installed(app: &AppHandle) -> bool {
    let dir = model_dir(app);
    FILES.iter().all(|f| std::fs::metadata(dir.join(f.name)).map(|m| m.len() == f.size).unwrap_or(false))
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct OcrStatus {
    pub installed: bool,
    pub runner_found: bool,
    pub size_bytes: u64,
    pub model: String,
    pub downloading: bool,
}

static DOWNLOADING: Mutex<Option<CancellationToken>> = Mutex::new(None);

pub fn status(app: &AppHandle) -> OcrStatus {
    OcrStatus {
        installed: installed(app),
        runner_found: server_exe(app).is_some(),
        size_bytes: total_size(),
        model: format!("{REPO} ({})", FILES[0].name),
        downloading: DOWNLOADING.lock().is_some(),
    }
}

// ---------------------------------------------------------------- download

/// Hosts the download may touch: Hugging Face and the storage it redirects to.
pub fn allowed_download_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    h == "huggingface.co" || h.ends_with(".huggingface.co") || h == "hf.co" || h.ends_with(".hf.co")
}

fn file_url(name: &str) -> String {
    format!("https://huggingface.co/{REPO}/resolve/{REVISION}/{name}")
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Progress {
    downloaded: u64,
    total: u64,
    file: String,
    done: bool,
    error: Option<String>,
}

/// Download both files (resuming a partial file), check SHA-256, then move into place.
pub async fn download(app: &AppHandle) -> AppResult<()> {
    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;
    let cancel = {
        let mut d = DOWNLOADING.lock();
        if d.is_some() {
            return Err(AppError::new("ocr_busy", "กำลังดาวน์โหลดอยู่แล้ว"));
        }
        let c = CancellationToken::new();
        *d = Some(c.clone());
        c
    };
    let res: AppResult<()> = async {
        let dir = model_dir(app);
        tokio::fs::create_dir_all(&dir).await?;
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(20))
            .read_timeout(Duration::from_secs(120))
            .user_agent("BotAsk")
            // follow redirects only to Hugging Face hosts
            .redirect(reqwest::redirect::Policy::custom(|a| {
                if a.previous().len() > 8 {
                    a.error("too many redirects")
                } else if a.url().host_str().is_some_and(allowed_download_host) && a.url().scheme() == "https" {
                    a.follow()
                } else {
                    a.stop()
                }
            }))
            .build()
            .map_err(|e| AppError::new("ocr_download", e.to_string()))?;
        let total = total_size();
        let mut base = 0u64;
        for f in FILES.iter() {
            let dest = dir.join(f.name);
            if std::fs::metadata(&dest).map(|m| m.len() == f.size).unwrap_or(false) {
                base += f.size;
                continue;
            }
            let part = dir.join(format!("{}.part", f.name));
            let have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0).min(f.size);
            let mut req = client.get(file_url(f.name));
            if have > 0 {
                req = req.header(reqwest::header::RANGE, format!("bytes={have}-"));
            }
            let resp = req.send().await.map_err(|e| AppError::new("ocr_download", format!("ดาวน์โหลดไม่ได้: {}", e.without_url())))?;
            let resumed = resp.status() == reqwest::StatusCode::PARTIAL_CONTENT;
            if !resp.status().is_success() {
                return Err(AppError::new("ocr_download", format!("Hugging Face ตอบ {}", resp.status())));
            }
            let mut file = tokio::fs::OpenOptions::new().create(true).write(true).append(resumed).truncate(!resumed).open(&part).await?;
            let mut got = if resumed { have } else { 0 };
            let mut stream = resp.bytes_stream();
            let mut last_emit = Instant::now();
            loop {
                let chunk = tokio::select! {
                    c = stream.next() => c,
                    _ = cancel.cancelled() => return Err(AppError::cancelled()),
                };
                let Some(chunk) = chunk else { break };
                let chunk = chunk.map_err(|e| AppError::new("ocr_download", format!("การดาวน์โหลดหลุด: {}", e.without_url())))?;
                file.write_all(&chunk).await?;
                got += chunk.len() as u64;
                if last_emit.elapsed() > Duration::from_millis(400) {
                    last_emit = Instant::now();
                    emit(app, "ocr-download", Progress { downloaded: base + got, total, file: f.name.into(), done: false, error: None });
                }
            }
            file.flush().await?;
            drop(file);
            emit(app, "ocr-download", Progress { downloaded: base + got, total, file: format!("ตรวจไฟล์ {}", f.name), done: false, error: None });
            let p2 = part.clone();
            let hash = tokio::task::spawn_blocking(move || sha256_file(&p2)).await.map_err(|e| AppError::new("join", e.to_string()))??;
            if hash != f.sha256 {
                let _ = std::fs::remove_file(&part);
                return Err(AppError::new("ocr_download", format!("ไฟล์ {} ไม่ตรงกับที่ควรเป็น (SHA-256) — ลบแล้ว ลองดาวน์โหลดใหม่", f.name)));
            }
            std::fs::rename(&part, &dest)?;
            base += f.size;
        }
        Ok(())
    }
    .await;
    *DOWNLOADING.lock() = None;
    let error = res.as_ref().err().map(|e| e.message.clone());
    emit(app, "ocr-download", Progress { downloaded: if res.is_ok() { total_size() } else { 0 }, total: total_size(), file: String::new(), done: true, error });
    res
}

pub fn cancel_download() {
    if let Some(c) = DOWNLOADING.lock().as_ref() {
        c.cancel();
    }
}

fn sha256_file(p: &Path) -> AppResult<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

// ---------------------------------------------------------------- server (sidecar)

struct Server {
    child: std::process::Child,
    port: u16,
    last_used: Instant,
}

static SERVER: tokio::sync::Mutex<Option<Server>> = tokio::sync::Mutex::const_new(None);

/// The bundled `llama-server.exe` (Tauri puts sidecars next to the app's exe) and the folder
/// with its DLLs (bundled as resources).
pub fn server_exe(app: &AppHandle) -> Option<(PathBuf, PathBuf)> {
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let exe = exe_dir.join("llama-server.exe");
    let dlls = app.path().resource_dir().ok().map(|r| r.join("llama-dlls")).filter(|d| d.is_dir()).unwrap_or_else(|| exe_dir.join("llama-dlls"));
    exe.is_file().then_some((exe, dlls))
}

fn free_port() -> AppResult<u16> {
    let l = std::net::TcpListener::bind("127.0.0.1:0")?;
    Ok(l.local_addr()?.port())
}

async fn ensure_server(app: &AppHandle) -> AppResult<u16> {
    let mut guard = SERVER.lock().await;
    if let Some(s) = guard.as_mut() {
        if s.child.try_wait().ok().flatten().is_none() {
            s.last_used = Instant::now();
            return Ok(s.port);
        }
        *guard = None;
    }
    if !installed(app) {
        return Err(AppError::new("ocr_missing", "ยังไม่ได้ติดตั้ง Typhoon OCR — ไปที่ ตั้งค่า › การอ่านรูปภาพ"));
    }
    let (exe, dlls) = server_exe(app).ok_or_else(|| AppError::new("ocr_runner", "ไม่พบ llama-server ที่มากับแอป — ติดตั้งแอปใหม่"))?;
    let dir = model_dir(app);
    let port = free_port()?;
    let mut cmd = std::process::Command::new(&exe);
    cmd.args([
        "-m",
        &dir.join(FILES[0].name).to_string_lossy(),
        "--mmproj",
        &dir.join(FILES[1].name).to_string_lossy(),
        "--jinja",
        "--reasoning",
        "off",
        "-c",
        CTX,
        "--image-max-tokens",
        IMAGE_MAX_TOKENS,
        "--host",
        "127.0.0.1",
        "--port",
        &port.to_string(),
        "--no-webui",
    ])
    .current_dir(&dlls)
    .stdin(std::process::Stdio::null())
    .stdout(std::process::Stdio::null())
    .stderr(std::process::Stdio::null());
    // the DLLs live in a folder of their own: let the loader find them
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut paths = vec![dlls.clone()];
    paths.extend(std::env::split_paths(&path));
    if let Ok(p) = std::env::join_paths(paths) {
        cmd.env("PATH", p);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let child = cmd.spawn().map_err(|e| AppError::new("ocr_runner", format!("เปิด llama-server ไม่ได้: {e}")))?;
    *guard = Some(Server { child, port, last_used: Instant::now() });
    drop(guard);
    // wait until the model is loaded
    let health = format!("http://127.0.0.1:{port}/health");
    let started = Instant::now();
    loop {
        if let Ok(r) = local_client().get(&health).timeout(Duration::from_secs(2)).send().await {
            if r.status().is_success() {
                break;
            }
        }
        if started.elapsed() > Duration::from_secs(180) {
            stop().await;
            return Err(AppError::new("ocr_runner", "llama-server เปิดไม่ขึ้นภายใน 3 นาที"));
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    spawn_idle_watch();
    Ok(port)
}

fn spawn_idle_watch() {
    tauri::async_runtime::spawn(async {
        loop {
            tokio::time::sleep(Duration::from_secs(30)).await;
            let mut g = SERVER.lock().await;
            match g.as_mut() {
                None => return,
                Some(s) if s.last_used.elapsed() > IDLE => {
                    let _ = s.child.kill();
                    *g = None;
                    return;
                }
                _ => {}
            }
        }
    });
}

/// For exit paths outside async code: kill the OCR server if it runs.
pub fn stop_blocking() {
    if let Ok(mut g) = SERVER.try_lock() {
        if let Some(mut s) = g.take() {
            let _ = s.child.kill();
        }
    }
}

pub async fn stop() {
    if let Some(mut s) = SERVER.lock().await.take() {
        let _ = s.child.kill();
    }
}

/// Plain client for 127.0.0.1 only (no proxy).
fn local_client() -> &'static reqwest::Client {
    static C: once_cell::sync::Lazy<reqwest::Client> =
        once_cell::sync::Lazy::new(|| reqwest::Client::builder().no_proxy().connect_timeout(Duration::from_secs(5)).build().expect("client"));
    &C
}

// ---------------------------------------------------------------- image prep + output

/// Decode, convert to RGB and enlarge so the long side is at least `MIN_LONG_SIDE` (Lanczos,
/// aspect kept). Images already large enough are only re-encoded. Returns PNG bytes.
pub fn prepare_image(bytes: &[u8]) -> AppResult<Vec<u8>> {
    let img = image::load_from_memory(bytes).map_err(|e| AppError::new("image", format!("อ่านรูปไม่ได้: {e}")))?;
    let rgb = image::DynamicImage::ImageRgb8(img.to_rgb8());
    let (w, h) = (rgb.width(), rgb.height());
    let long = w.max(h).max(1);
    let out = if long < MIN_LONG_SIDE {
        let scale = MIN_LONG_SIDE as f64 / long as f64;
        let (nw, nh) = (((w as f64) * scale).round().max(1.0) as u32, ((h as f64) * scale).round().max(1.0) as u32);
        rgb.resize_exact(nw, nh, image::imageops::FilterType::Lanczos3)
    } else {
        rgb
    };
    let mut buf = std::io::Cursor::new(Vec::new());
    out.write_to(&mut buf, image::ImageFormat::Png).map_err(|e| AppError::new("image", e.to_string()))?;
    Ok(buf.into_inner())
}

/// Shrink (never enlarge) so the long side is at most `max_long`; PNG out. For images sent to
/// the gateway's vision models.
pub fn fit_image(bytes: &[u8], max_long: u32) -> AppResult<Vec<u8>> {
    let img = image::load_from_memory(bytes).map_err(|e| AppError::new("image", format!("อ่านรูปไม่ได้: {e}")))?;
    let img = if img.width().max(img.height()) > max_long { img.resize(max_long, max_long, image::imageops::FilterType::Lanczos3) } else { img };
    let mut buf = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(img.to_rgb8()).write_to(&mut buf, image::ImageFormat::Png).map_err(|e| AppError::new("image", e.to_string()))?;
    Ok(buf.into_inner())
}

/// The card's `parse_elements`: a JSON list (maybe in a ```json fence, maybe cut at the token
/// limit — then the last incomplete element is dropped).
pub fn parse_elements(raw: &str) -> Vec<Value> {
    let text = match raw.find("```json\n") {
        Some(s) => {
            let body = &raw[s + 8..];
            body.find("\n```").map(|e| &body[..e]).unwrap_or(body)
        }
        None => raw,
    }
    .trim();
    if let Ok(Value::Array(a)) = serde_json::from_str::<Value>(text) {
        return a;
    }
    // a single JSON object holding the list
    if let Ok(Value::Object(o)) = serde_json::from_str::<Value>(text) {
        if let Some(Value::Array(a)) = o.values().find(|v| v.is_array()) {
            return a.clone();
        }
    }
    if let Some(cut) = text.rfind("{\"bbox\":") {
        let head = text[..cut].trim_end().trim_end_matches(',');
        if let Ok(Value::Array(a)) = serde_json::from_str::<Value>(&format!("{head}]")) {
            return a;
        }
    }
    vec![]
}

/// The card's `to_markdown`: element texts in reading order, without headers/footers.
pub fn to_markdown(elements: &[Value]) -> String {
    let skip = ["header", "footer", "page_footnote"];
    elements
        .iter()
        .filter(|e| !skip.contains(&e.get("category").and_then(Value::as_str).unwrap_or("")))
        .filter_map(|e| e.get("text").and_then(Value::as_str).filter(|t| !t.is_empty()))
        .collect::<Vec<_>>()
        .join("\n\n")
}

// ---------------------------------------------------------------- OCR

fn cache_get(app: &AppHandle, hash: &str) -> Option<String> {
    use rusqlite::OptionalExtension;
    state(app).db.lock().query_row("SELECT text FROM ocr_cache WHERE hash=?1", [hash], |r| r.get(0)).optional().ok().flatten()
}

fn cache_put(app: &AppHandle, hash: &str, text: &str) {
    let _ = state(app).db.lock().execute("INSERT OR REPLACE INTO ocr_cache(hash,text,created_at) VALUES(?1,?2,?3)", rusqlite::params![hash, text, now()]);
}

/// OCR one image (any format `image` reads). Markdown text; cached by the image's hash.
pub async fn ocr_image(app: &AppHandle, bytes: Vec<u8>, cancel: &CancellationToken) -> AppResult<String> {
    let hash = hex(&Sha256::digest(&bytes));
    if let Some(t) = cache_get(app, &hash) {
        return Ok(t);
    }
    let png = tokio::task::spawn_blocking(move || prepare_image(&bytes)).await.map_err(|e| AppError::new("join", e.to_string()))??;
    use base64::Engine;
    let url = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&png));
    let port = ensure_server(app).await?;
    let body = json!({
        "model": "typhoon-ocr2",
        "messages": [{"role": "user", "content": [
            {"type": "image_url", "image_url": {"url": url}},
            {"type": "text", "text": PROMPT}
        ]}],
        "temperature": 0.0,
        "max_tokens": MAX_ANSWER_TOKENS,
    });
    let send = local_client().post(format!("http://127.0.0.1:{port}/v1/chat/completions")).json(&body).timeout(Duration::from_secs(900)).send();
    let resp = tokio::select! {
        r = send => r.map_err(|e| AppError::new("ocr", format!("OCR ไม่ตอบ: {}", e.without_url())))?,
        _ = cancel.cancelled() => return Err(AppError::cancelled()),
    };
    if let Some(s) = SERVER.lock().await.as_mut() {
        s.last_used = Instant::now();
    }
    if !resp.status().is_success() {
        return Err(AppError::new("ocr", format!("OCR ตอบ {}", resp.status())));
    }
    let v: Value = resp.json().await.map_err(|e| AppError::new("ocr", e.to_string()))?;
    let raw = v.pointer("/choices/0/message/content").and_then(Value::as_str).unwrap_or_default();
    let elements = parse_elements(raw);
    let text = if elements.is_empty() { raw.trim().to_string() } else { to_markdown(&elements) };
    cache_put(app, &hash, &text);
    Ok(text)
}

// ---------------------------------------------------------------- PDF pages as images

/// Render one PDF page (1-based) to PNG with Windows' built-in PDF renderer.
#[cfg(windows)]
pub fn render_pdf_page(path: &Path, page: usize) -> AppResult<Vec<u8>> {
    use windows::core::HSTRING;
    use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
    use windows::Storage::StorageFile;
    use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
    let we = |e: windows::core::Error| AppError::new("pdf_render", format!("แปลงหน้า PDF เป็นภาพไม่ได้: {e}"));
    // WinRT needs COM on this thread (a blocking worker)
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str())).map_err(we)?.join().map_err(we)?;
    let doc = PdfDocument::LoadFromFileAsync(&file).map_err(we)?.join().map_err(we)?;
    let count = doc.PageCount().map_err(we)? as usize;
    if page == 0 || page > count {
        return Err(AppError::new("pdf_render", format!("ไม่มีหน้า {page} (มี {count} หน้า)")));
    }
    let p = doc.GetPage((page - 1) as u32).map_err(we)?;
    let size = p.Size().map_err(we)?;
    let opts = PdfPageRenderOptions::new().map_err(we)?;
    // render at about 2,000 px on the long side (≥ the 1,600 px the model needs)
    let long = size.Width.max(size.Height).max(1.0);
    let scale = 2000.0 / long;
    opts.SetDestinationWidth((size.Width * scale).round() as u32).map_err(we)?;
    opts.SetDestinationHeight((size.Height * scale).round() as u32).map_err(we)?;
    let stream = InMemoryRandomAccessStream::new().map_err(we)?;
    p.RenderWithOptionsToStreamAsync(&stream, &opts).map_err(we)?.join().map_err(we)?;
    let n = stream.Size().map_err(we)? as u32;
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).map_err(we)?).map_err(we)?;
    reader.LoadAsync(n).map_err(we)?.join().map_err(we)?;
    let mut buf = vec![0u8; n as usize];
    reader.ReadBytes(&mut buf).map_err(we)?;
    Ok(buf)
}

#[cfg(not(windows))]
pub fn render_pdf_page(_path: &Path, _page: usize) -> AppResult<Vec<u8>> {
    Err(AppError::new("pdf_render", "รองรับเฉพาะ Windows"))
}

// ---------------------------------------------------------------- commands

#[tauri::command]
pub fn ocr_status(app: AppHandle) -> OcrStatus {
    status(&app)
}

#[tauri::command]
pub async fn ocr_download(app: AppHandle) -> AppResult<OcrStatus> {
    download(&app).await?;
    Ok(status(&app))
}

#[tauri::command]
pub fn ocr_cancel_download() {
    cancel_download();
}

#[tauri::command]
pub async fn ocr_remove(app: AppHandle) -> AppResult<OcrStatus> {
    stop().await;
    let dir = model_dir(&app);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    Ok(status(&app))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_images_are_enlarged_to_1600_on_the_long_side() {
        let img = image::RgbImage::from_pixel(400, 300, image::Rgb([255, 255, 255]));
        let mut buf = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(img).write_to(&mut buf, image::ImageFormat::Png).unwrap();
        let out = image::load_from_memory(&prepare_image(buf.get_ref()).unwrap()).unwrap();
        assert_eq!((out.width(), out.height()), (1600, 1200));
    }

    #[test]
    fn large_images_keep_their_size() {
        let img = image::RgbImage::from_pixel(2000, 100, image::Rgb([0, 0, 0]));
        let mut buf = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(img).write_to(&mut buf, image::ImageFormat::Png).unwrap();
        let out = image::load_from_memory(&prepare_image(buf.get_ref()).unwrap()).unwrap();
        assert_eq!((out.width(), out.height()), (2000, 100));
    }

    #[test]
    fn parses_the_cards_output_format() {
        let raw = "```json\n[{\"bbox\":[0,0,10,10],\"category\":\"header\",\"text\":\"หัวกระดาษ\"},{\"bbox\":[0,10,10,20],\"category\":\"title\",\"text\":\"# รายงาน\"},{\"bbox\":[0,20,10,30],\"category\":\"figure\",\"text\":\"\"},{\"bbox\":[0,30,10,40],\"category\":\"table\",\"text\":\"<table><tr><td>1</td></tr></table>\"}]\n```";
        let e = parse_elements(raw);
        assert_eq!(e.len(), 4);
        assert_eq!(to_markdown(&e), "# รายงาน\n\n<table><tr><td>1</td></tr></table>");
    }

    #[test]
    fn a_cut_answer_keeps_the_complete_elements() {
        let raw = "```json\n[{\"bbox\":[0,0,1,1],\"category\":\"text\",\"text\":\"ก\"},{\"bbox\":[0,1,1,2],\"category\":\"text\",\"text\":\"ข";
        let e = parse_elements(raw);
        assert_eq!(e.len(), 1);
        assert_eq!(to_markdown(&e), "ก");
    }

    #[test]
    fn download_hosts_are_limited_to_hugging_face() {
        assert!(allowed_download_host("huggingface.co"));
        assert!(allowed_download_host("cas-bridge.xethub.hf.co"));
        assert!(allowed_download_host("cdn-lfs.huggingface.co"));
        assert!(!allowed_download_host("evil-huggingface.co"));
        assert!(!allowed_download_host("example.com"));
        assert!(file_url("x.gguf").contains(REVISION), "downloads are pinned to a revision");
    }

    #[test]
    fn prompt_is_the_cards_prompt() {
        assert!(PROMPT.starts_with("- Extract layout information from the provided PDF image."));
        assert!(PROMPT.ends_with("- Final output must be a single JSON object."));
        assert_eq!(PROMPT.lines().count(), 12);
        assert!(PROMPT.contains("\n  1) For 'figure', the text field must be an empty string.\n"));
    }
}
