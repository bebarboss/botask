//! Every call to the model goes through here: agent rounds, history summaries, chunk summaries,
//! capability tests. One place to
//!
//! * hold the request until it fits the key's tokens-per-minute budget (`ask_core::quota`),
//! * treat a 429 as "wait and resend the same request" — never as an error the agent sees,
//! * log each request: estimate, real usage, time spent waiting, number of 429s.
//!
//! Waiting is reported through `on_wait` so the agent can save a checkpoint and the UI can show
//! "กำลังรอโควตา" without writing anything into the chat history.

use crate::db::now;
use crate::state::state;
use ask_core::gateway::{ChatRequest, ChatResult, Gateway, GatewayStatus, StreamEvent};
use ask_core::quota::Gate;
use ask_core::{tokens, AppError, AppResult, CancellationToken};
use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::AppHandle;

/// Without a `Retry-After`, back off this long after a 429 (then 2×, capped at the window).
const DEFAULT_429_WAIT_SECS: u64 = 20;
/// Stop waiting after this much 429 time in one request; the task stops with a checkpoint.
const MAX_429_WAIT: Duration = Duration::from_secs(30 * 60);
/// With a fallback model configured, give up on the primary sooner so the agent can switch.
pub const FAILOVER_429_WAIT: Duration = Duration::from_secs(5 * 60);
/// Re-check the gate at least this often while waiting (settings may change, others finish).
const POLL: Duration = Duration::from_secs(5);

/// Limits for one `stream` / `complete` call.
#[derive(Debug, Clone, Copy)]
pub struct RetryLimits {
    /// after this much cumulative 429 wait, return `model_failover` (or stop if no failover)
    pub max_429: Duration,
}

impl Default for RetryLimits {
    fn default() -> Self {
        Self { max_429: MAX_429_WAIT }
    }
}

impl RetryLimits {
    pub fn with_failover() -> Self {
        Self { max_429: FAILOVER_429_WAIT }
    }
}

/// Whether the agent should try the bot's fallback model for this error.
pub fn should_failover(err: &AppError) -> bool {
    matches!(err.code.as_str(), "model_failover" | "quota_exhausted" | "unreachable" | "http_5xx" | "http_timeout" | "stream_broken")
}

#[cfg(test)]
mod failover_tests {
    use super::*;

    #[test]
    fn failover_codes() {
        assert!(should_failover(&AppError::new("model_failover", "x")));
        assert!(should_failover(&AppError::new("quota_exhausted", "x")));
        assert!(should_failover(&AppError::new("unreachable", "x")));
        assert!(!should_failover(&AppError::new("http_401", "x")));
        assert!(!should_failover(&AppError::cancelled()));
    }
}

/// Who is calling (for the log).
#[derive(Debug, Clone, Default)]
pub struct CallInfo {
    /// "agent" | "compact" | "chunk" | "routine" | "test"
    pub kind: &'static str,
    pub task_id: Option<String>,
    pub chat_id: Option<String>,
}

impl CallInfo {
    pub fn new(kind: &'static str) -> Self {
        Self { kind, ..Default::default() }
    }
    pub fn task(kind: &'static str, task_id: &str, chat_id: &str) -> Self {
        Self { kind, task_id: Some(task_id.into()), chat_id: Some(chat_id.into()) }
    }
}

/// Reported while a request is held back.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QuotaWait {
    /// unix ms when the request is expected to go
    pub until: i64,
    /// "quota" (budget full) | "429" (gateway said slow down)
    pub reason: &'static str,
    /// tokens this request needs (prompt + max_tokens)
    pub need: u64,
}

pub type OnWait<'a> = &'a mut (dyn FnMut(Option<QuotaWait>) + Send);

/// Monotonic milliseconds shared by every caller (the window must not jump with the wall clock).
fn mono_ms() -> u64 {
    static START: once_cell::sync::Lazy<Instant> = once_cell::sync::Lazy::new(Instant::now);
    START.elapsed().as_millis() as u64
}

async fn sleep_or_cancel(d: Duration, cancel: &CancellationToken) -> AppResult<()> {
    tokio::select! {
        _ = tokio::time::sleep(d) => Ok(()),
        _ = cancel.cancelled() => Err(AppError::cancelled()),
    }
}

/// Hold until the request fits. Returns the time spent waiting.
async fn wait_for_budget(app: &AppHandle, need: u64, cancel: &CancellationToken, on_wait: OnWait<'_>) -> AppResult<Duration> {
    let st = state(app);
    let t0 = Instant::now();
    let mut reported = false;
    loop {
        let (limit, pct) = {
            let s = st.settings.read();
            (s.tpm_limit, s.tpm_threshold_pct)
        };
        let gate = st.quota.lock().check(mono_ms(), need, limit, pct);
        match gate {
            Gate::Go => {
                if reported {
                    on_wait(None);
                }
                return Ok(t0.elapsed());
            }
            Gate::Wait { ms } => {
                let blocked = st.quota.lock().blocked_until() > mono_ms();
                on_wait(Some(QuotaWait { until: now() + ms as i64, reason: if blocked { "429" } else { "quota" }, need }));
                reported = true;
                sleep_or_cancel(Duration::from_millis(ms).min(POLL), cancel).await.inspect_err(|_| on_wait(None))?;
            }
        }
    }
}

fn usage_total(r: &ChatResult) -> Option<(u64, u64)> {
    r.usage.as_ref().map(|u| (u.prompt_tokens, u.completion_tokens))
}

struct LogRow<'a> {
    info: &'a CallInfo,
    model: &'a str,
    est: u64,
    usage: Option<(u64, u64)>,
    wait: Duration,
    n429: u32,
    error: Option<&'a str>,
}

fn log(app: &AppHandle, r: LogRow) {
    let st = state(app);
    let _ = st.db.lock().execute(
        "INSERT INTO llm_logs(ts,kind,task_id,chat_id,model,est_tokens,prompt_tokens,completion_tokens,wait_ms,n429,ok,error) \
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
        rusqlite::params![
            now(),
            r.info.kind,
            r.info.task_id,
            r.info.chat_id,
            r.model,
            r.est as i64,
            r.usage.map(|u| u.0 as i64),
            r.usage.map(|u| u.1 as i64),
            r.wait.as_millis() as i64,
            r.n429,
            r.error.is_none(),
            r.error,
        ],
    );
}

/// Book-keeping for one request across its 429 retries.
struct Attempt<'a> {
    info: &'a CallInfo,
    req: &'a ChatRequest,
    need: u64,
    prompt_est: u64,
    waited: Duration,
    n429: u32,
    wait_429: Duration,
    limits: RetryLimits,
}

enum Step {
    Done(AppResult<ChatResult>),
    Resend,
}

impl<'a> Attempt<'a> {
    fn new(info: &'a CallInfo, req: &'a ChatRequest, limits: RetryLimits) -> Self {
        Self {
            info,
            req,
            need: tokens::request(req),
            prompt_est: tokens::prompt(req),
            waited: Duration::ZERO,
            n429: 0,
            wait_429: Duration::ZERO,
            limits,
        }
    }

    /// Wait for room, then reserve. Returns the reservation id.
    async fn before_send(&mut self, app: &AppHandle, cancel: &CancellationToken, on_wait: OnWait<'_>) -> AppResult<u64> {
        self.waited += wait_for_budget(app, self.need, cancel, on_wait).await?;
        Ok(state(app).quota.lock().reserve(mono_ms(), self.need))
    }

    fn log(&self, app: &AppHandle, usage: Option<(u64, u64)>, error: Option<&str>) {
        log(app, LogRow { info: self.info, model: &self.req.model, est: self.need, usage, wait: self.waited, n429: self.n429, error });
    }

    fn after(&mut self, app: &AppHandle, id: u64, res: AppResult<ChatResult>) -> Step {
        let st = state(app);
        match res {
            Ok(r) => {
                let usage = usage_total(&r);
                // without a usage report, count the prompt estimate + what came back
                let actual = usage.map(|u| u.0 + u.1).unwrap_or_else(|| self.prompt_est + tokens::count(&r.content));
                st.quota.lock().settle(id, actual);
                self.log(app, usage, None);
                Step::Done(Ok(r))
            }
            Err(e) if e.is_rate_limited() => {
                // the gateway refused before running the model, so drop the reservation — but
                // nothing may go out until the gateway's own window has room again
                st.quota.lock().release(id);
                self.n429 += 1;
                let secs = e.retry_after_secs.unwrap_or_else(|| (DEFAULT_429_WAIT_SECS << (self.n429 - 1).min(2)).min(60)).max(1);
                self.wait_429 += Duration::from_secs(secs);
                if self.wait_429 > self.limits.max_429 {
                    let mins = self.limits.max_429.as_secs().max(60) / 60;
                    let (code, msg) = if self.limits.max_429 < MAX_429_WAIT {
                        (
                            "model_failover",
                            format!("gateway ตอบ 429 เกิน {mins} นาทีบนโมเดลนี้ — จะลองโมเดลสำรองถ้ามี"),
                        )
                    } else {
                        (
                            "quota_exhausted",
                            format!("gateway ตอบ 429 ต่อเนื่องเกิน {mins} นาที — หยุดงานไว้ก่อน กด \"ทำต่อ\" ได้เมื่อโควตาว่าง"),
                        )
                    };
                    self.log(app, None, Some(&msg));
                    return Step::Done(Err(AppError::new(code, msg)));
                }
                st.quota.lock().block_until(mono_ms() + secs * 1000);
                Step::Resend
            }
            Err(e) => {
                // 400/401/… or cancelled: the model did not run (or we stopped it)
                st.quota.lock().release(id);
                self.log(app, None, Some(&e.message));
                Step::Done(Err(e))
            }
        }
    }
}

/// Streaming call (agent rounds). A resend after 429 first resets the streamed text.
#[allow(clippy::too_many_arguments)]
pub async fn stream(
    app: &AppHandle,
    info: &CallInfo,
    gw: &Gateway,
    req: &ChatRequest,
    on_event: &mut (dyn FnMut(StreamEvent) + Send),
    on_status: &mut (dyn FnMut(GatewayStatus) + Send),
    on_wait: OnWait<'_>,
    cancel: &CancellationToken,
    limits: RetryLimits,
) -> AppResult<ChatResult> {
    let mut a = Attempt::new(info, req, limits);
    let mut first = true;
    loop {
        let id = a.before_send(app, cancel, on_wait).await?;
        if !first {
            on_event(StreamEvent::Reset);
        }
        first = false;
        let res = gw.stream_chat(req, on_event, on_status, cancel).await;
        if let Step::Done(r) = a.after(app, id, res) {
            return r;
        }
    }
}

/// Non-streaming call (summaries, chunk analysis, tests).
pub async fn complete(
    app: &AppHandle,
    info: &CallInfo,
    gw: &Gateway,
    req: &ChatRequest,
    cancel: &CancellationToken,
    on_wait: OnWait<'_>,
) -> AppResult<ChatResult> {
    complete_with(app, info, gw, req, cancel, on_wait, RetryLimits::default()).await
}

pub async fn complete_with(
    app: &AppHandle,
    info: &CallInfo,
    gw: &Gateway,
    req: &ChatRequest,
    cancel: &CancellationToken,
    on_wait: OnWait<'_>,
    limits: RetryLimits,
) -> AppResult<ChatResult> {
    let mut a = Attempt::new(info, req, limits);
    loop {
        let id = a.before_send(app, cancel, on_wait).await?;
        let res = tokio::select! {
            r = gw.complete(req) => r,
            _ = cancel.cancelled() => Err(AppError::cancelled()),
        };
        if let Step::Done(r) = a.after(app, id, res) {
            return r;
        }
    }
}

/// `complete` for callers that don't show waiting (tests, routines' summaries).
pub async fn complete_quiet(app: &AppHandle, info: &CallInfo, gw: &Gateway, req: &ChatRequest) -> AppResult<ChatResult> {
    let cancel = CancellationToken::new();
    complete(app, info, gw, req, &cancel, &mut |_| {}).await
}
