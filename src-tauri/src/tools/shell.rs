//! `powershell` — `powershell.exe -NoProfile -NonInteractive -Command`, with a timeout that
//! kills the whole process tree, an output cap and a configurable deny list.

use super::*;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncReadExt;

const MAX_OUTPUT: usize = 30_000;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn normalize(s: &str) -> String {
    s.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The first deny-list entry the command contains (case/whitespace-insensitive).
pub fn denied_by(cmd: &str, deny: &[String]) -> Option<String> {
    let c = normalize(cmd);
    deny.iter().find(|d| !d.trim().is_empty() && c.contains(&normalize(d))).cloned()
}

pub fn kill_tree(pid: u32) {
    let mut c = std::process::Command::new("taskkill");
    c.args(["/T", "/F", "/PID", &pid.to_string()]).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    let _ = c.status();
}

pub struct PowerShell;

#[async_trait]
impl Tool for PowerShell {
    fn name(&self) -> &'static str {
        "powershell"
    }
    fn description(&self) -> String {
        "รันคำสั่ง PowerShell บนเครื่องนี้ (ไม่มีหน้าต่าง, ไม่โหลด profile) ในโฟลเดอร์งาน คืน exit code, stdout, stderr ใช้กับ build/test/git/คำสั่งระบบ ห้ามรันคำสั่งที่ต้องโต้ตอบ".into()
    }
    fn schema(&self) -> Value {
        json!({"type":"object","properties":{
            "command":{"type":"string"},
            "timeout_secs":{"type":"integer","description":"หมดเวลา (วินาที) ค่าเริ่มต้นตามตั้งค่า สูงสุด 1800"},
            "cwd":{"type":"string","description":"โฟลเดอร์ที่รัน (ว่าง = โฟลเดอร์งาน)"}},"required":["command"]})
    }
    fn risk(&self) -> Risk {
        Risk::Write
    }
    fn group(&self) -> Group {
        Group::Terminal
    }
    fn title(&self, args: &Value) -> String {
        let c: String = opt_str(args, "command").unwrap_or_default().chars().take(90).collect();
        format!("รัน {c}")
    }
    async fn assess(&self, ctx: &ToolCtx, args: &Value) -> Assessment {
        let cmd = opt_str(args, "command").unwrap_or_default();
        let deny = denied_by(&cmd, &ctx.settings.deny_list);
        Assessment {
            title: "รันคำสั่ง PowerShell".into(),
            context: ctx.workspace.as_ref().map(|w| format!("ในโฟลเดอร์ {}", w.display())).unwrap_or_default(),
            preview: Preview::Command { command: cmd },
            will_fail: deny.is_some(),
            ..Default::default()
        }
    }
    async fn execute(&self, ctx: &ToolCtx, args: Value) -> AppResult<ToolOutput> {
        let cmd = arg_str(&args, "command")?;
        if let Some(d) = denied_by(&cmd, &ctx.settings.deny_list) {
            return Err(AppError::new("denied", format!("คำสั่งนี้อยู่ใน deny list ({d}) — รันไม่ได้ ห้ามพยายามเลี่ยง")));
        }
        let cwd = match opt_str(&args, "cwd") {
            Some(c) => ctx.resolve(&c)?,
            None => match ctx.workspace.clone().or_else(|| ctx.settings.allowed_folders.first().map(std::path::PathBuf::from)) {
                Some(p) => ctx.resolve(&p.to_string_lossy())?,
                None => return Err(AppError::new("cwd", "ยังไม่มีโฟลเดอร์งาน — เลือกโฟลเดอร์งานในหัวแชทก่อน")),
            },
        };
        let timeout = opt_u64(&args, "timeout_secs").unwrap_or(ctx.settings.shell_timeout_secs.max(5)).clamp(1, 1800);
        let script = format!(
            "[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; $OutputEncoding=[System.Text.Encoding]::UTF8; $ProgressPreference='SilentlyContinue'; {cmd}"
        );
        let mut c = tokio::process::Command::new("powershell.exe");
        c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script])
            .current_dir(&cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        c.creation_flags(CREATE_NO_WINDOW);
        let mut child = c.spawn().map_err(|e| AppError::new("spawn", format!("เปิด PowerShell ไม่ได้: {e}")))?;
        let pid = child.id().unwrap_or(0);
        let mut so = child.stdout.take().expect("stdout");
        let mut se = child.stderr.take().expect("stderr");
        let read_out = async move {
            let mut b = Vec::new();
            let _ = (&mut so).take(4 * 1024 * 1024).read_to_end(&mut b).await;
            b
        };
        let read_err = async move {
            let mut b = Vec::new();
            let _ = (&mut se).take(1024 * 1024).read_to_end(&mut b).await;
            b
        };
        let run = async {
            let (o, e, status) = tokio::join!(read_out, read_err, child.wait());
            (o, e, status)
        };
        let started = std::time::Instant::now();
        let (out, err, code, note) = tokio::select! {
            (o, e, s) = run => (o, e, s.ok().and_then(|s| s.code()), String::new()),
            _ = tokio::time::sleep(Duration::from_secs(timeout)) => {
                kill_tree(pid);
                (vec![], vec![], None, format!("หมดเวลา {timeout} วินาที — หยุด process ทั้งชุดแล้ว"))
            }
            _ = ctx.cancel.cancelled() => {
                kill_tree(pid);
                return Err(AppError::cancelled());
            }
        };
        let cap = |b: Vec<u8>| {
            let s = String::from_utf8_lossy(&b).into_owned();
            let n = s.chars().count();
            if n > MAX_OUTPUT {
                let tail: String = s.chars().skip(n - MAX_OUTPUT).collect();
                format!("… (ตัด {} ตัวอักษรแรกออก)\n{tail}", n - MAX_OUTPUT)
            } else {
                s
            }
        };
        let (mut out, mut err) = (cap(out), cap(err));
        // build/test commands: the bot gets the errors and the summary, not the progress noise
        let mut condensed = false;
        if super::condense::is_build_or_test(&cmd) {
            if let Some(c) = super::condense::condense(&out) {
                out = c;
                condensed = true;
            }
            if let Some(c) = super::condense::condense(&err) {
                err = c;
                condensed = true;
            }
        }
        let mut text = format!(
            "exit code: {} · {:.1} วินาที · cwd: {}\n",
            code.map(|c| c.to_string()).unwrap_or_else(|| "-".into()),
            started.elapsed().as_secs_f32(),
            cwd.display()
        );
        if !note.is_empty() {
            text.push_str(&format!("{note}\n"));
        }
        if condensed {
            text.push_str("(คำสั่ง build/test: แสดงเฉพาะ error และบรรทัดสรุป)\n");
        }
        if !out.trim().is_empty() {
            text.push_str("--- stdout ---\n");
            text.push_str(out.trim_end());
            text.push('\n');
        }
        if !err.trim().is_empty() {
            text.push_str("--- stderr ---\n");
            text.push_str(err.trim_end());
            text.push('\n');
        }
        if out.trim().is_empty() && err.trim().is_empty() && note.is_empty() {
            text.push_str("(ไม่มี output)\n");
        }
        Ok(ToolOutput { text, meta: Some(json!({"terminal": {"command": cmd, "exit": code}})), ..Default::default() })
    }
}
