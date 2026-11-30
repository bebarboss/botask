//! Context management: count tokens every round, cut long tool output, summarise old history
//! when the context is nearly full.

use serde_json::Value;

/// Tool output longer than this is cut (head + tail kept).
pub const MAX_TOOL_CHARS: usize = 8_000;
/// Compact once the prompt is estimated above this share of the context window.
/// Late and deep (keep little) so it happens rarely and in one big batch: every compaction
/// is an extra request, and frequent small ones cost more than they save.
pub const COMPACT_AT: f64 = 0.85;
/// After compaction the kept tail should fit in this share.
pub const KEEP_SHARE: f64 = 0.25;

/// The history-summary request keeps at most this many characters of old messages.
pub const COMPACT_INPUT_CHARS: usize = 40_000;

/// Token count with the bundled tiktoken tokenizer (the agent calibrates it against the
/// gateway's reported usage).
pub fn est_tokens(s: &str) -> u64 {
    ask_core::tokens::count(s) + 1
}

/// Keep the head and tail of a long text, marking the cut.
pub fn truncate_middle(s: &str, max_chars: usize) -> String {
    let n = s.chars().count();
    if n <= max_chars {
        return s.to_string();
    }
    let head: String = s.chars().take(max_chars * 2 / 3).collect();
    let tail: String = s.chars().skip(n - max_chars / 3).collect();
    format!("{head}\n… [ตัดออก {} ตัวอักษร] …\n{tail}", n - head.chars().count() - tail.chars().count())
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
    const HEAD: usize = MAX_TOOL_CHARS * 3 / 4;
    const TAIL: usize = MAX_TOOL_CHARS / 5;
    let head: String = s.chars().take(HEAD).collect();
    let tail: String = s.chars().skip(n - TAIL).collect();
    format!("{head}\n\n… [ตัดออก {} ตัวอักษร — ใช้ offset/limit หรือค้นให้แคบลงเพื่ออ่านส่วนที่ต้องการ] …\n\n{tail}", n - HEAD - TAIL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_output_is_capped_at_every_length() {
        for n in [MAX_TOOL_CHARS, MAX_TOOL_CHARS + 1, 12_000, 15_000, 100_000] {
            let s = "ก".repeat(n);
            let out = truncate_output(&s);
            assert!(out.chars().count() <= MAX_TOOL_CHARS + 120, "n={n}: {}", out.chars().count());
        }
        assert_eq!(truncate_output("short"), "short");
    }
}
