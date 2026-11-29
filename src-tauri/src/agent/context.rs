//! Context management: count tokens every round, cut long tool output, summarise old history
//! when the context is nearly full.

use serde_json::Value;

/// Tool output longer than this is cut (head + tail kept).
pub const MAX_TOOL_CHARS: usize = 16_000;
/// Compact once the prompt is estimated above this share of the context window.
pub const COMPACT_AT: f64 = 0.75;
/// After compaction the kept tail should fit in this share.
pub const KEEP_SHARE: f64 = 0.35;

/// Rough token estimate (no tokenizer download needed): ASCII ≈ 4 chars/token,
/// Thai and other scripts ≈ 1.25 chars/token.
pub fn est_tokens(s: &str) -> u64 {
    let (mut ascii, mut other) = (0u64, 0u64);
    for c in s.chars() {
        if c.is_ascii() {
            ascii += 1;
        } else {
            other += 1;
        }
    }
    ascii / 4 + (other * 4) / 5 + 1
}

pub fn est_value(v: &Value) -> u64 {
    match v {
        Value::String(s) => est_tokens(s),
        Value::Array(a) => a.iter().map(est_value).sum(),
        Value::Object(o) => {
            o.iter()
                .map(|(k, v)| {
                    // images: count a flat ~800 tokens instead of the base64 length
                    if k == "image_url" {
                        800
                    } else {
                        est_value(v)
                    }
                })
                .sum::<u64>()
                + 4
        }
        _ => 1,
    }
}

pub fn est_messages(msgs: &[Value]) -> u64 {
    msgs.iter().map(est_value).sum()
}

pub fn truncate_output(s: &str) -> String {
    let n = s.chars().count();
    if n <= MAX_TOOL_CHARS {
        return s.to_string();
    }
    let head: String = s.chars().take(12_000).collect();
    let tail: String = s.chars().skip(n - 3_000).collect();
    format!("{head}\n\n… [ตัดออก {} ตัวอักษร — ใช้ offset/limit หรือค้นให้แคบลงเพื่ออ่านส่วนที่ต้องการ] …\n\n{tail}", n - 15_000)
}
