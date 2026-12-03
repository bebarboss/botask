//! Desktop agent: Windows UI Automation on a dedicated COM thread (UI elements stay on the
//! thread that created them). When a window exposes no usable tree, OCR is the fallback:
//! capture the window (xcap) → Windows.Media.Ocr (Thai when the language pack is installed)
//! → text with boxes → `click_text` with SendInput.

use ask_core::{AppError, AppResult};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowInfo {
    pub hwnd: u32,
    pub title: String,
    pub app: String,
    pub pid: u32,
    pub minimized: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct OcrWord {
    pub text: String,
    /// screen coordinates (physical px)
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopView {
    pub window: String,
    pub tree: String,
    pub highlight: Option<u32>,
}

#[cfg(windows)]
mod imp {
    use super::*;
    use uiautomation::core::{UIAutomation, UIElement};
    use uiautomation::patterns::{UIExpandCollapsePattern, UIInvokePattern, UISelectionItemPattern, UITogglePattern, UIValuePattern};

    pub struct DesktopState {
        automation: UIAutomation,
        refs: HashMap<u32, (UIElement, String, String)>,
        next: u32,
    }

    type Job = Box<dyn FnOnce(&mut DesktopState) + Send>;

    #[derive(Clone)]
    pub struct DesktopHandle {
        tx: std::sync::mpsc::Sender<Job>,
    }

    impl DesktopHandle {
        pub fn start() -> Self {
            let (tx, rx) = std::sync::mpsc::channel::<Job>();
            std::thread::Builder::new()
                .name("botask-uia".into())
                .spawn(move || {
                    let automation = match UIAutomation::new() {
                        Ok(a) => a,
                        Err(e) => {
                            log::warn!("UI Automation unavailable: {e}");
                            // drain jobs with an error-free no-op state is impossible; just exit
                            return;
                        }
                    };
                    let mut st = DesktopState { automation, refs: HashMap::new(), next: 1 };
                    while let Ok(job) = rx.recv() {
                        job(&mut st);
                    }
                })
                .expect("uia thread");
            Self { tx }
        }

        pub async fn run<R: Send + 'static>(&self, f: impl FnOnce(&mut DesktopState) -> AppResult<R> + Send + 'static) -> AppResult<R> {
            let (otx, orx) = tokio::sync::oneshot::channel();
            self.tx
                .send(Box::new(move |s| {
                    let _ = otx.send(f(s));
                }))
                .map_err(|_| AppError::new("uia", "UI Automation ใช้ไม่ได้บนเครื่องนี้"))?;
            orx.await.map_err(|_| AppError::new("uia", "UI Automation ไม่ตอบ"))?
        }
    }

    fn ue(e: uiautomation::Error) -> AppError {
        AppError::new("uia", format!("UI Automation: {e}"))
    }

    impl DesktopState {
        pub fn window_element(&self, hwnd: u32) -> AppResult<UIElement> {
            use windows::Win32::Foundation::HWND;
            let h = HWND(hwnd as usize as *mut core::ffi::c_void);
            self.automation.element_from_handle(h.into()).map_err(|_| AppError::new("no_window", format!("ไม่พบหน้าต่าง {hwnd} แล้ว — เรียก list_windows ใหม่")))
        }

        /// Compact control tree of a window; refs are valid until the next snapshot.
        pub fn snapshot(&mut self, hwnd: u32) -> AppResult<(String, usize)> {
            let root = self.window_element(hwnd)?;
            let walker = self.automation.get_control_view_walker().map_err(ue)?;
            self.refs.clear();
            self.next = 1;
            let mut lines = Vec::new();
            let mut useful = 0usize;
            let mut stack: Vec<(UIElement, usize)> = vec![(root, 0)];
            while let Some((el, depth)) = stack.pop() {
                if lines.len() >= 600 {
                    lines.push("… (ตัดที่ 600 รายการ)".into());
                    break;
                }
                let ct = el.get_control_type().map(|c| format!("{c:?}")).unwrap_or_default();
                let name: String = el.get_name().unwrap_or_default().replace('\n', " ").chars().take(120).collect();
                let aid = el.get_automation_id().unwrap_or_default();
                let enabled = el.is_enabled().unwrap_or(true);
                let off = el.is_offscreen().unwrap_or(false);
                if !off {
                    let r = self.next;
                    self.next += 1;
                    let pad = " ".repeat(depth.min(14));
                    let mut line = format!("{pad}[ref={r}] {ct} \"{name}\"");
                    if !aid.is_empty() {
                        line.push_str(&format!(" id={aid}"));
                    }
                    if !enabled {
                        line.push_str(" [disabled]");
                    }
                    if !name.is_empty() || !aid.is_empty() {
                        useful += 1;
                    }
                    lines.push(line);
                    self.refs.insert(r, (el.clone(), ct, name));
                }
                if depth < 25 {
                    let mut kids = Vec::new();
                    if let Ok(mut c) = walker.get_first_child(&el) {
                        loop {
                            kids.push(c.clone());
                            if kids.len() > 300 {
                                break;
                            }
                            match walker.get_next_sibling(&c) {
                                Ok(n) => c = n,
                                Err(_) => break,
                            }
                        }
                    }
                    for k in kids.into_iter().rev() {
                        stack.push((k, depth + 1));
                    }
                }
            }
            Ok((lines.join("\n"), useful))
        }

        pub fn element(&self, r: u32) -> AppResult<&(UIElement, String, String)> {
            self.refs.get(&r).ok_or_else(|| AppError::new("stale_ref", format!("ไม่พบ ref={r} — เรียก window_snapshot ใหม่")))
        }

        pub fn act(&self, r: u32, action: &str, value: Option<&str>) -> AppResult<String> {
            let (el, ct, name) = self.element(r)?;
            let label = format!("{ct} \"{name}\"");
            match action {
                "invoke" => match el.get_pattern::<UIInvokePattern>() {
                    Ok(p) => p.invoke().map_err(ue)?,
                    Err(_) => el.click().map_err(ue)?,
                },
                "set_value" => {
                    let v = value.unwrap_or_default();
                    match el.get_pattern::<UIValuePattern>() {
                        Ok(p) => p.set_value(v).map_err(ue)?,
                        Err(_) => {
                            el.set_focus().map_err(ue)?;
                            el.send_text(v, 5).map_err(ue)?;
                        }
                    }
                }
                "toggle" => el.get_pattern::<UITogglePattern>().map_err(|_| AppError::new("uia", format!("{label} สลับเปิด/ปิดไม่ได้")))?.toggle().map_err(ue)?,
                "expand" => el.get_pattern::<UIExpandCollapsePattern>().map_err(|_| AppError::new("uia", format!("{label} ขยายไม่ได้")))?.expand().map_err(ue)?,
                "select" => el.get_pattern::<UISelectionItemPattern>().map_err(|_| AppError::new("uia", format!("{label} เลือกไม่ได้")))?.select().map_err(ue)?,
                "focus" => el.set_focus().map_err(ue)?,
                "send_keys" => el.send_keys(value.unwrap_or_default(), 20).map_err(ue)?,
                _ => return Err(AppError::new("uia", "action ไม่ถูกต้อง")),
            }
            Ok(label)
        }

        pub fn focus_window(&self, hwnd: u32) -> AppResult<()> {
            let el = self.window_element(hwnd)?;
            let _ = el.set_focus();
            Ok(())
        }

        pub fn send_keys_window(&self, hwnd: u32, keys: &str) -> AppResult<()> {
            self.window_element(hwnd)?.send_keys(keys, 20).map_err(ue)
        }
    }

    pub fn click_at(x: i32, y: i32) -> AppResult<()> {
        let m = uiautomation::inputs::Mouse::new();
        m.click(&uiautomation::types::Point::new(x, y)).map_err(ue)
    }
}

#[cfg(windows)]
pub use imp::{click_at, DesktopHandle};

pub fn list_windows() -> AppResult<Vec<WindowInfo>> {
    let ws = xcap::Window::all().map_err(|e| AppError::new("windows", format!("อ่านรายการหน้าต่างไม่ได้: {e}")))?;
    Ok(ws
        .into_iter()
        .filter_map(|w| {
            let title = w.title().ok()?;
            if title.trim().is_empty() {
                return None;
            }
            Some(WindowInfo { hwnd: w.id().ok()?, title, app: w.app_name().unwrap_or_default(), pid: w.pid().unwrap_or(0), minimized: w.is_minimized().unwrap_or(false) })
        })
        .collect())
}

fn find_window(hwnd: u32) -> AppResult<xcap::Window> {
    xcap::Window::all()
        .map_err(|e| AppError::new("windows", e.to_string()))?
        .into_iter()
        .find(|w| w.id().ok() == Some(hwnd))
        .ok_or_else(|| AppError::new("no_window", format!("ไม่พบหน้าต่าง {hwnd} — เรียก list_windows ใหม่")))
}

/// Capture a window (or the primary monitor when `hwnd` is None) → (image, screen x, screen y).
pub fn capture(hwnd: Option<u32>) -> AppResult<(image::RgbaImage, i32, i32)> {
    match hwnd {
        Some(h) => {
            let w = find_window(h)?;
            if w.is_minimized().unwrap_or(false) {
                return Err(AppError::new("minimized", "หน้าต่างถูกย่ออยู่ — ใช้ focus_window ก่อน"));
            }
            let img = w.capture_image().map_err(|e| AppError::new("capture", format!("จับภาพหน้าต่างไม่ได้: {e}")))?;
            Ok((img, w.x().unwrap_or(0), w.y().unwrap_or(0)))
        }
        None => {
            let m = xcap::Monitor::all()
                .map_err(|e| AppError::new("capture", e.to_string()))?
                .into_iter()
                .find(|m| m.is_primary().unwrap_or(false))
                .ok_or_else(|| AppError::new("capture", "ไม่พบจอหลัก"))?;
            let img = m.capture_image().map_err(|e| AppError::new("capture", format!("จับภาพหน้าจอไม่ได้: {e}")))?;
            Ok((img, m.x().unwrap_or(0), m.y().unwrap_or(0)))
        }
    }
}

/// Windows.Media.Ocr over an RGBA image; boxes are shifted by (ox, oy) into screen coords.
#[cfg(windows)]
pub fn ocr(img: &image::RgbaImage, ox: i32, oy: i32) -> AppResult<(Vec<OcrWord>, Vec<String>)> {
    use windows::core::HSTRING;
    use windows::Globalization::Language;
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;
    let we = |e: windows::core::Error| AppError::new("ocr", format!("OCR: {e}"));
    let thai = Language::CreateLanguage(&HSTRING::from("th")).map_err(we)?;
    let engine = if OcrEngine::IsLanguageSupported(&thai).unwrap_or(false) {
        OcrEngine::TryCreateFromLanguage(&thai).map_err(we)?
    } else {
        OcrEngine::TryCreateFromUserProfileLanguages().map_err(we)?
    };
    let (w, h) = img.dimensions();
    let max = OcrEngine::MaxImageDimension().unwrap_or(10000);
    if w > max || h > max {
        return Err(AppError::new("ocr", "ภาพใหญ่เกินที่ OCR รับได้"));
    }
    let mut bgra = img.as_raw().clone();
    for px in bgra.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    let dw = DataWriter::new().map_err(we)?;
    dw.WriteBytes(&bgra).map_err(we)?;
    let buf = dw.DetachBuffer().map_err(we)?;
    let bmp = SoftwareBitmap::CreateCopyFromBuffer(&buf, BitmapPixelFormat::Bgra8, w as i32, h as i32).map_err(we)?;
    let result = engine.RecognizeAsync(&bmp).map_err(we)?.join().map_err(we)?;
    let mut words = Vec::new();
    let mut lines = Vec::new();
    for line in result.Lines().map_err(we)? {
        let mut lt = Vec::new();
        let mut first: Option<(i32, i32)> = None;
        for word in line.Words().map_err(we)? {
            let t = word.Text().map_err(we)?.to_string();
            let r = word.BoundingRect().map_err(we)?;
            let ww = OcrWord { text: t.clone(), x: ox + r.X as i32, y: oy + r.Y as i32, w: r.Width as i32, h: r.Height as i32 };
            first.get_or_insert((ww.x, ww.y));
            lt.push(t);
            words.push(ww);
        }
        // Thai has no spaces between words; the engine splits them — join without spaces then
        let joined = if lt.iter().any(|t| t.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c))) { lt.join("") } else { lt.join(" ") };
        let (x, y) = first.unwrap_or((ox, oy));
        lines.push(format!("({x},{y}) {joined}"));
    }
    Ok((words, lines))
}

/// Best match for `target` among OCR words (single word, or consecutive words joined).
pub fn find_text(words: &[OcrWord], target: &str) -> Option<(i32, i32)> {
    let t = target.trim().to_lowercase();
    if t.is_empty() {
        return None;
    }
    if let Some(w) = words.iter().find(|w| w.text.to_lowercase() == t) {
        return Some((w.x + w.w / 2, w.y + w.h / 2));
    }
    for i in 0..words.len() {
        let mut acc = String::new();
        let mut acc_sp = String::new();
        for j in i..words.len().min(i + 8) {
            acc.push_str(&words[j].text.to_lowercase());
            if !acc_sp.is_empty() {
                acc_sp.push(' ');
            }
            acc_sp.push_str(&words[j].text.to_lowercase());
            if acc == t || acc_sp == t || acc.contains(&t) || acc_sp.contains(&t) {
                let (a, b) = (&words[i], &words[j]);
                return Some(((a.x + b.x + b.w) / 2, (a.y.min(b.y) + (a.y + a.h).max(b.y + b.h)) / 2));
            }
        }
    }
    None
}

/// PNG data URL of an image, downscaled to at most `max_w` px wide.
pub fn to_data_url(img: image::RgbaImage, max_w: u32) -> AppResult<String> {
    use base64::Engine;
    let img = if img.width() > max_w {
        let h = (img.height() as f64 * max_w as f64 / img.width() as f64) as u32;
        image::imageops::resize(&img, max_w, h.max(1), image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| AppError::new("png", e.to_string()))?;
    Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)))
}
