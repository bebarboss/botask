/**
 * Windows desktop automation via PowerShell + Win32 (no native npm deps).
 * Only used when process.platform === "win32".
 */
import { execFile } from "node:child_process";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";

const execFileAsync = promisify(execFile);

export function isHostDesktopSupported() {
  return process.platform === "win32";
}

async function runPowerShell(script) {
  const dir = await mkdtemp(join(tmpdir(), "botask-host-"));
  const ps1 = join(dir, "run.ps1");
  try {
    await writeFile(ps1, script, "utf8");
    const { stdout, stderr } = await execFileAsync(
      "powershell.exe",
      ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", ps1],
      { windowsHide: true, maxBuffer: 32 * 1024 * 1024 },
    );
    return { stdout: stdout?.toString() ?? "", stderr: stderr?.toString() ?? "" };
  } finally {
    await rm(dir, { recursive: true, force: true }).catch(() => {});
  }
}

const WIN32_HELPERS = `
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class BotAskInput {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int X, int Y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint dwFlags, uint dx, uint dy, uint dwData, UIntPtr dwExtraInfo);
  [DllImport("user32.dll")] public static extern void keybd_event(byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);
  public const uint MOUSEEVENTF_LEFTDOWN = 0x0002;
  public const uint MOUSEEVENTF_LEFTUP = 0x0004;
  public const uint MOUSEEVENTF_RIGHTDOWN = 0x0008;
  public const uint MOUSEEVENTF_RIGHTUP = 0x0010;
  public const uint MOUSEEVENTF_WHEEL = 0x0800;
  public const uint KEYEVENTF_KEYUP = 0x0002;
}
"@
`;

/** Capture primary screen as PNG buffer. */
export async function takeScreenshot() {
  const dir = await mkdtemp(join(tmpdir(), "botask-shot-"));
  const pngPath = join(dir, "screen.png");
  // Escape for PowerShell single-quoted path
  const escaped = pngPath.replace(/'/g, "''");
  try {
    await runPowerShell(`
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
$bounds = [System.Windows.Forms.SystemInformation]::VirtualScreen
$bmp = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($bounds.X, $bounds.Y, 0, 0, $bmp.Size)
$bmp.Save('${escaped}', [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose()
Write-Output "ok|$($bounds.Width)|$($bounds.Height)|$($bounds.X)|$($bounds.Y)"
`);
    const buf = await readFile(pngPath);
    return { png: buf, mimeType: "image/png" };
  } finally {
    await rm(dir, { recursive: true, force: true }).catch(() => {});
  }
}

export async function clickAt(x, y, { button = "left", double = false } = {}) {
  const xi = Math.round(Number(x));
  const yi = Math.round(Number(y));
  if (!Number.isFinite(xi) || !Number.isFinite(yi)) {
    throw new Error("x and y must be numbers");
  }
  const down =
    button === "right"
      ? "BotAskInput::MOUSEEVENTF_RIGHTDOWN"
      : "BotAskInput::MOUSEEVENTF_LEFTDOWN";
  const up =
    button === "right"
      ? "BotAskInput::MOUSEEVENTF_RIGHTUP"
      : "BotAskInput::MOUSEEVENTF_LEFTUP";
  const times = double ? 2 : 1;
  await runPowerShell(`
${WIN32_HELPERS}
[BotAskInput]::SetCursorPos(${xi}, ${yi}) | Out-Null
Start-Sleep -Milliseconds 30
for ($i = 0; $i -lt ${times}; $i++) {
  [BotAskInput]::mouse_event(${down}, 0, 0, 0, [UIntPtr]::Zero)
  [BotAskInput]::mouse_event(${up}, 0, 0, 0, [UIntPtr]::Zero)
  if ($i -lt ${times} - 1) { Start-Sleep -Milliseconds 80 }
}
Write-Output "ok"
`);
  return { ok: true, x: xi, y: yi, button, double };
}

export async function drag(fromX, fromY, toX, toY) {
  const fx = Math.round(Number(fromX));
  const fy = Math.round(Number(fromY));
  const tx = Math.round(Number(toX));
  const ty = Math.round(Number(toY));
  await runPowerShell(`
${WIN32_HELPERS}
[BotAskInput]::SetCursorPos(${fx}, ${fy}) | Out-Null
Start-Sleep -Milliseconds 20
[BotAskInput]::mouse_event([BotAskInput]::MOUSEEVENTF_LEFTDOWN, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 40
[BotAskInput]::SetCursorPos(${tx}, ${ty}) | Out-Null
Start-Sleep -Milliseconds 40
[BotAskInput]::mouse_event([BotAskInput]::MOUSEEVENTF_LEFTUP, 0, 0, 0, [UIntPtr]::Zero)
Write-Output "ok"
`);
  return { ok: true, from: { x: fx, y: fy }, to: { x: tx, y: ty } };
}

export async function scroll(x, y, deltaY) {
  const xi = Math.round(Number(x));
  const yi = Math.round(Number(y));
  // Web-style: positive deltaY = scroll down. Win32: positive = wheel up.
  const wheel = Math.round(Number(deltaY) || 0);
  const notches = wheel === 0 ? 1 : Math.max(1, Math.round(Math.abs(wheel) / 120));
  const winWheel = (wheel >= 0 ? -1 : 1) * notches * 120;
  // mouse_event expects unsigned dwData; negative values wrap in unchecked context.
  await runPowerShell(`
${WIN32_HELPERS}
[BotAskInput]::SetCursorPos(${xi}, ${yi}) | Out-Null
$w = [BitConverter]::ToUInt32([BitConverter]::GetBytes([int]${winWheel}), 0)
[BotAskInput]::mouse_event([BotAskInput]::MOUSEEVENTF_WHEEL, 0, 0, $w, [UIntPtr]::Zero)
Write-Output "ok"
`);
  return { ok: true, x: xi, y: yi, deltaY: wheel };
}

/** Type UTF-16 text via SendKeys (special chars escaped). */
export async function typeText(text) {
  const raw = String(text ?? "");
  // SendKeys: wrap specials in {}; '{' → '{{}', '}' → '{}}'
  const escaped = raw
    .replace(/[+\^%~()\[\]{}]/g, (ch) => `{${ch}}`)
    .replace(/'/g, "''");
  await runPowerShell(`
Add-Type -AssemblyName System.Windows.Forms
[System.Windows.Forms.SendKeys]::SendWait('${escaped}')
Write-Output "ok"
`);
  return { ok: true, length: raw.length };
}

const VK = {
  enter: 0x0d,
  return: 0x0d,
  tab: 0x09,
  escape: 0x1b,
  esc: 0x1b,
  backspace: 0x08,
  delete: 0x2e,
  space: 0x20,
  up: 0x26,
  down: 0x28,
  left: 0x25,
  right: 0x27,
  home: 0x24,
  end: 0x23,
  pageup: 0x21,
  pagedown: 0x22,
  f1: 0x70,
  f2: 0x71,
  f3: 0x72,
  f4: 0x73,
  f5: 0x74,
  f6: 0x75,
  f7: 0x76,
  f8: 0x77,
  f9: 0x78,
  f10: 0x79,
  f11: 0x7a,
  f12: 0x7b,
  ctrl: 0x11,
  control: 0x11,
  alt: 0x12,
  shift: 0x10,
  win: 0x5b,
  meta: 0x5b,
  cmd: 0x5b,
};

function resolveVk(token) {
  const t = String(token).toLowerCase().trim();
  if (VK[t] != null) return VK[t];
  if (t.length === 1) {
    const c = t.toUpperCase().charCodeAt(0);
    if (c >= 0x30 && c <= 0x39) return c; // 0-9
    if (c >= 0x41 && c <= 0x5a) return c; // A-Z
  }
  throw new Error(`Unknown key: ${token}`);
}

/** Press a key combo like "ctrl+c" or "enter". */
export async function pressKey(combo) {
  const parts = String(combo ?? "")
    .split("+")
    .map((p) => p.trim())
    .filter(Boolean);
  if (parts.length === 0) throw new Error("key combo required");
  const codes = parts.map(resolveVk);
  const mods = codes.slice(0, -1);
  const main = codes[codes.length - 1];
  const downMods = mods
    .map((vk) => `[BotAskInput]::keybd_event(${vk}, 0, 0, [UIntPtr]::Zero)`)
    .join("\n");
  const upMods = [...mods]
    .reverse()
    .map(
      (vk) =>
        `[BotAskInput]::keybd_event(${vk}, 0, [BotAskInput]::KEYEVENTF_KEYUP, [UIntPtr]::Zero)`,
    )
    .join("\n");
  await runPowerShell(`
${WIN32_HELPERS}
${downMods}
[BotAskInput]::keybd_event(${main}, 0, 0, [UIntPtr]::Zero)
[BotAskInput]::keybd_event(${main}, 0, [BotAskInput]::KEYEVENTF_KEYUP, [UIntPtr]::Zero)
${upMods}
Write-Output "ok"
`);
  return { ok: true, key: combo };
}
