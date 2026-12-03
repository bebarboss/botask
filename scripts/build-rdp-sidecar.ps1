# Build botask-rdp and place it where Tauri externalBin expects it.
param(
  [ValidateSet('debug', 'release')]
  [string]$Profile = 'release'
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
Set-Location $root
if ($Profile -eq 'release') {
  cargo build -p botask-rdp --release
} else {
  cargo build -p botask-rdp
}
$src = Join-Path $target "$Profile\botask-rdp.exe"
if (-not (Test-Path $src)) { throw "missing $src" }
$bin = Join-Path $root 'src-tauri\binaries'
New-Item -ItemType Directory -Force $bin | Out-Null
$dst = Join-Path $bin 'botask-rdp-x86_64-pc-windows-msvc.exe'
Copy-Item -Force $src $dst
Write-Host "Copied ($Profile) -> $dst"
