//! Path sandbox: every path is canonicalised (resolving `..`, symlinks and junctions) and must
//! land inside an allowed folder. For a path that does not exist yet, the nearest existing
//! ancestor is canonicalised and the remaining plain components are appended.

use ask_core::{AppError, AppResult};
use std::path::{Component, Path, PathBuf};

fn canon(p: &Path) -> Option<PathBuf> {
    dunce::canonicalize(p).ok()
}

/// Canonical form of a path that may not exist yet.
pub fn canonical_any(p: &Path) -> AppResult<PathBuf> {
    if let Some(c) = canon(p) {
        return Ok(c);
    }
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = p.to_path_buf();
    loop {
        if let Some(c) = canon(&cur) {
            let mut out = c;
            for r in rest.iter().rev() {
                out.push(r);
            }
            return Ok(out);
        }
        let name = cur.file_name().map(|n| n.to_os_string());
        match (name, cur.parent()) {
            (Some(n), Some(parent)) => {
                rest.push(n);
                cur = parent.to_path_buf();
            }
            _ => return Err(AppError::new("path", format!("path ไม่ถูกต้อง: {}", p.display()))),
        }
    }
}

pub fn resolve(input: &str, base: Option<&Path>, roots: &[PathBuf]) -> AppResult<PathBuf> {
    let input = input.trim().trim_matches('"');
    if input.is_empty() {
        return Err(AppError::new("path", "ไม่ได้ระบุ path"));
    }
    let raw = PathBuf::from(input);
    let joined = if raw.is_absolute() {
        raw
    } else {
        match base {
            Some(b) => b.join(raw),
            None => return Err(AppError::new("path", "ใช้ path เต็ม (ยังไม่มีโฟลเดอร์งาน)")),
        }
    };
    // `..` in the part that doesn't exist yet can't be resolved by canonicalize — refuse it
    if joined.components().any(|c| matches!(c, Component::ParentDir)) && canon(&joined).is_none() {
        return Err(AppError::new("sandbox", "ห้ามใช้ `..` ใน path ที่ยังไม่มีอยู่"));
    }
    let real = canonical_any(&joined)?;
    if is_allowed(&real, roots) {
        Ok(real)
    } else {
        Err(AppError::new(
            "sandbox",
            format!("path นี้อยู่นอกโฟลเดอร์ที่อนุญาต: {} — เพิ่มโฟลเดอร์ได้ที่ ตั้งค่า › ความปลอดภัย", real.display()),
        ))
    }
}

pub fn is_allowed(real: &Path, roots: &[PathBuf]) -> bool {
    // a root that doesn't exist yet can't be canonicalised — compare its absolute form instead
    roots.iter().filter_map(|r| canon(r).or_else(|| r.is_absolute().then(|| r.clone()))).any(|root| {
        let a = real.to_string_lossy().to_lowercase();
        let b = root.to_string_lossy().to_lowercase();
        let b = b.trim_end_matches('\\');
        a == b || a.starts_with(&format!("{b}\\"))
    })
}
