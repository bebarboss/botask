//! Token estimates with a real BPE tokenizer (tiktoken `o200k_base`, bundled — no download).
//! The gateway's models may use other tokenizers, so the agent still calibrates these counts
//! against the `usage` the gateway reports; for the per-minute guard they are close enough and
//! far better than a character heuristic for Thai.

use crate::gateway::ChatRequest;
use serde_json::Value;

/// Per-message overhead (role, separators), as OpenAI documents for chat formats.
const PER_MESSAGE: u64 = 4;
/// An image part: flat cost (the gateway's real cost depends on the model and image size).
pub const IMAGE_TOKENS: u64 = 800;

pub fn count(text: &str) -> u64 {
    if text.is_empty() {
        return 0;
    }
    tiktoken_rs::o200k_base_singleton().encode_ordinary(text).len() as u64
}

fn count_value(v: &Value) -> u64 {
    match v {
        Value::String(s) => count(s),
        Value::Array(a) => a.iter().map(count_value).sum(),
        Value::Object(o) => o
            .iter()
            .map(|(k, v)| match k.as_str() {
                "image_url" => IMAGE_TOKENS,
                // keys of the message envelope cost little; count only what the model reads
                "type" => 0,
                "role" | "id" | "tool_call_id" => 1,
                _ => count_value(v),
            })
            .sum(),
        Value::Null => 0,
        other => count(&other.to_string()),
    }
}

/// Prompt tokens of a list of chat messages.
pub fn messages(msgs: &[Value]) -> u64 {
    msgs.iter().map(|m| PER_MESSAGE + count_value(m)).sum::<u64>() + 3
}

/// Tool definitions are sent as JSON; count their JSON text.
pub fn tools(specs: &[Value]) -> u64 {
    specs.iter().map(|t| count(&t.to_string())).sum()
}

/// Prompt estimate (without the answer).
pub fn prompt(req: &ChatRequest) -> u64 {
    messages(&req.messages) + tools(&req.tools)
}

/// What a request may cost at most: prompt + `max_tokens` (what the per-minute guard reserves).
pub fn request(req: &ChatRequest) -> u64 {
    prompt(req) + req.max_tokens.unwrap_or(4_096)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn counts_english_and_thai() {
        assert_eq!(count(""), 0);
        let en = count("The quick brown fox jumps over the lazy dog.");
        assert!((8..=12).contains(&en), "english: {en}");
        // Thai has no spaces and costs more tokens per character than English
        let th = count("สรุปสาเหตุปัญหาแต่ละข้อจากคอลัมน์รายละเอียดและวิธีแก้");
        assert!(th >= 10, "thai: {th}");
    }

    #[test]
    fn request_adds_max_tokens_and_tools() {
        let req = ChatRequest {
            model: "m".into(),
            messages: vec![json!({"role": "user", "content": "hello"})],
            tools: vec![json!({"type": "function", "function": {"name": "read", "description": "read a file", "parameters": {"type": "object"}}})],
            max_tokens: Some(1_000),
            temperature: None,
        };
        let p = prompt(&req);
        assert!(p > 5 && p < 60, "prompt: {p}");
        assert_eq!(request(&req), p + 1_000);
    }

    #[test]
    fn images_cost_a_flat_amount() {
        let with_img = messages(&[json!({"role": "user", "content": [
            {"type": "text", "text": "hi"},
            {"type": "image_url", "image_url": {"url": "data:image/png;base64,AAAA"}}
        ]})]);
        let without = messages(&[json!({"role": "user", "content": [{"type": "text", "text": "hi"}]})]);
        assert_eq!(with_img - without, IMAGE_TOKENS);
    }
}
