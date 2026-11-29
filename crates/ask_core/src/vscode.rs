//! Import model definitions from VS Code's `chatLanguageModels.json` (same scheme as DocAsk).
//! The `apiKey` field (a `${input:…}` secret reference) is skipped and never read.

use crate::errors::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub tool_calling: bool,
    pub vision: bool,
    pub context_window: u64,
    pub max_output_tokens: u64,
}

impl Default for ModelInfo {
    fn default() -> Self {
        Self { id: String::new(), name: String::new(), tool_calling: true, vision: false, context_window: 128_000, max_output_tokens: 8_192 }
    }
}

impl ModelInfo {
    pub fn named(id: &str) -> Self {
        Self { id: id.into(), name: id.into(), ..Self::default() }
    }
}

pub fn import_models(path: &Path) -> AppResult<Vec<ModelInfo>> {
    let bytes = std::fs::read(path)?;
    let text = String::from_utf8_lossy(&bytes);
    let v: Value = serde_json::from_str(&strip_jsonc(&text))?;
    let mut out = Vec::new();
    collect(&v, &mut out);
    out.dedup_by(|a, b| a.id == b.id);
    if out.is_empty() {
        return Err(AppError::new("import_empty", "ไม่พบรายการโมเดลในไฟล์ของ VS Code"));
    }
    Ok(out)
}

fn collect(v: &Value, out: &mut Vec<ModelInfo>) {
    match v {
        Value::Object(map) => {
            for (k, child) in map {
                if k.eq_ignore_ascii_case("apikey") {
                    continue;
                }
                if k == "models" {
                    if let Value::Array(items) = child {
                        out.extend(items.iter().filter_map(model_from));
                        continue;
                    }
                }
                collect(child, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|i| collect(i, out)),
        _ => {}
    }
}

fn model_from(v: &Value) -> Option<ModelInfo> {
    let o = v.as_object()?;
    let id = o.get("id").and_then(Value::as_str)?.trim().to_string();
    if id.is_empty() {
        return None;
    }
    let d = ModelInfo::default();
    let b = |k: &str, def: bool| o.get(k).and_then(Value::as_bool).unwrap_or(def);
    let n = |keys: &[&str], def: u64| keys.iter().find_map(|k| o.get(*k).and_then(Value::as_u64)).unwrap_or(def);
    Some(ModelInfo {
        name: o.get("name").and_then(Value::as_str).unwrap_or(&id).to_string(),
        tool_calling: b("toolCalling", d.tool_calling),
        vision: b("vision", d.vision),
        context_window: n(&["contextWindow", "maxInputTokens"], d.context_window),
        max_output_tokens: n(&["maxOutputTokens"], d.max_output_tokens),
        id,
    })
}

/// VS Code JSON may contain comments and trailing commas.
pub fn strip_jsonc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    let mut in_str = false;
    while let Some(c) = chars.next() {
        if in_str {
            out.push(c);
            if c == '\\' {
                if let Some(n) = chars.next() {
                    out.push(n);
                }
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                out.push(c);
            }
            '/' if chars.peek() == Some(&'/') => {
                for n in chars.by_ref() {
                    if n == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut prev = ' ';
                for n in chars.by_ref() {
                    if prev == '*' && n == '/' {
                        break;
                    }
                    prev = n;
                }
            }
            _ => out.push(c),
        }
    }
    let re = regex::Regex::new(r",(\s*[}\]])").unwrap();
    re.replace_all(&out, "$1").into_owned()
}
