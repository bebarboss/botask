//! Build and test output is mostly progress noise. For those commands the bot gets the error
//! lines (with a little context) and the summary lines only; everything else is dropped.

use once_cell::sync::Lazy;
use regex::Regex;

/// Output shorter than this is passed through unchanged.
const PASS_THROUGH: usize = 1_500;
/// Max characters after condensing.
const MAX_CHARS: usize = 4_000;
const BEFORE: usize = 2;
const AFTER: usize = 4;

static BUILD_CMD: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?ix)
        \b( cargo\s+(build|check|test|clippy|run|nextest)
          | (npm|pnpm|yarn|bun)\s+(run\s+)?(build|test|lint|typecheck|check)
          | npx\s+(tsc|eslint|jest|vitest|playwright)
          | tsc\b | eslint\b | jest\b | vitest\b
          | dotnet\s+(build|test|publish) | msbuild\b
          | (python\s+-m\s+)?pytest\b | go\s+(build|test|vet)
          | mvn\b | gradle(w)?\b | make\b | cmake\s+--build | ninja\b )",
    )
    .unwrap()
});

static ERROR_LINE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)(\berror\b|error\[|\berror:|\bfailed\b|\bfailure\b|panicked|^\s*FAIL\b|✗|×\s|\bexception\b|traceback|cannot find|could not|not found|undefined reference|\bTS\d{4}\b|assert(ion)?.*fail)",
    )
    .unwrap()
});

static SUMMARY_LINE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)(test result:|tests?\s+(passed|failed)|\d+\s+(passed|failed|errors?|warnings?)\b|build (succeeded|failed)|finished\b|found \d+ errors?|error\(s\)|exit code)").unwrap()
});

pub fn is_build_or_test(cmd: &str) -> bool {
    BUILD_CMD.is_match(cmd)
}

/// `None` = leave the output as it is.
pub fn condense(output: &str) -> Option<String> {
    if output.chars().count() <= PASS_THROUGH {
        return None;
    }
    let lines: Vec<&str> = output.lines().collect();
    let mut keep = vec![false; lines.len()];
    let mut errors = 0;
    for (i, l) in lines.iter().enumerate() {
        if ERROR_LINE.is_match(l) && !l.to_lowercase().contains("0 errors") && !l.contains("0 failed") {
            errors += 1;
            for k in keep.iter_mut().take((i + AFTER + 1).min(lines.len())).skip(i.saturating_sub(BEFORE)) {
                *k = true;
            }
        } else if SUMMARY_LINE.is_match(l) {
            keep[i] = true;
        }
    }
    let mut out = String::new();
    if errors == 0 {
        out.push_str(&format!("(ไม่พบบรรทัด error · ตัด output ออก {} บรรทัด · บรรทัดท้าย:)\n", lines.len().saturating_sub(5)));
        for l in lines.iter().rev().take(5).rev() {
            out.push_str(l);
            out.push('\n');
        }
        return Some(out);
    }
    out.push_str(&format!("(แสดงเฉพาะ error {errors} จุดและบรรทัดสรุป จาก {} บรรทัด)\n", lines.len()));
    let mut last = None;
    for (i, l) in lines.iter().enumerate() {
        if !keep[i] {
            continue;
        }
        if last.is_some_and(|p: usize| i > p + 1) {
            out.push_str("…\n");
        }
        out.push_str(l);
        out.push('\n');
        last = Some(i);
        if out.chars().count() > MAX_CHARS {
            out.push_str("… (error เพิ่มเติมถูกตัด)\n");
            break;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_build_and_test_commands() {
        for c in ["cargo test -p x", "npm run build", "npm test", "npx tsc --noEmit", "dotnet build", "python -m pytest -q", "go test ./...", "cd app; cargo clippy"] {
            assert!(is_build_or_test(c), "{c}");
        }
        for c in ["Get-ChildItem", "git status", "echo build"] {
            assert!(!is_build_or_test(c), "{c}");
        }
    }

    #[test]
    fn keeps_errors_with_context_and_the_summary() {
        let mut s = String::new();
        for i in 0..300 {
            s.push_str(&format!("   Compiling crate{i} v0.1.0\n"));
        }
        s.push_str("error[E0425]: cannot find value `x` in this scope\n --> src/main.rs:3:5\n  |\n3 |     x\n  |     ^ not found\n");
        for i in 0..100 {
            s.push_str(&format!("   Compiling late{i} v0.1.0\n"));
        }
        s.push_str("error: could not compile `app` (bin \"app\") due to 1 previous error\n");
        let out = condense(&s).unwrap();
        assert!(out.contains("error[E0425]"));
        assert!(out.contains("src/main.rs:3:5"), "context after the error");
        assert!(out.contains("could not compile"));
        assert!(!out.contains("crate5 "), "noise dropped");
        assert!(out.len() < 1_500, "{}", out.len());
    }

    #[test]
    fn success_keeps_only_the_tail() {
        let mut s = String::new();
        for i in 0..200 {
            s.push_str(&format!("test case_{i} ... ok\n"));
        }
        s.push_str("test result: ok. 200 passed; 0 failed; 0 ignored\n");
        let out = condense(&s).unwrap();
        assert!(out.contains("ไม่พบบรรทัด error"));
        assert!(out.contains("200 passed"));
        assert!(!out.contains("case_10 "));
    }

    #[test]
    fn short_output_is_untouched() {
        assert_eq!(condense("error: x\n"), None);
    }
}
