# Fetch the llama.cpp runtime that BotAsk bundles as a Tauri sidecar for on-device OCR
# (Typhoon OCR). Pinned to one release and checked by SHA-256. Run once before building:
#   powershell -ExecutionPolicy Bypass -File scripts/fetch-llama.ps1
#
# b12206 is the first llama.cpp release containing commit a691b23, the build the Typhoon OCR
# model card reports its results with. CPU build: runs on any x64 PC, no GPU driver needed.

$ErrorActionPreference = 'Stop'
$Tag = 'b12206'
$Asset = "llama-$Tag-bin-win-cpu-x64.zip"
$Sha256 = '48a19456881db8051b1fab8cbd60ca916e142bbe66d1a2dc97c5f7aad32d580b'
$Url = "https://github.com/ggml-org/llama.cpp/releases/download/$Tag/$Asset"

$root = Split-Path -Parent $PSScriptRoot
$bin = Join-Path $root 'src-tauri\binaries'
$exe = Join-Path $bin 'llama-server-x86_64-pc-windows-msvc.exe'
$dlls = Join-Path $bin 'llama-dlls'
$stamp = Join-Path $bin 'llama.version'

if ((Test-Path $exe) -and (Test-Path $stamp) -and ((Get-Content $stamp -Raw).Trim() -eq $Tag)) {
    Write-Host "llama.cpp $Tag already in place"
    exit 0
}

New-Item -ItemType Directory -Force $bin | Out-Null
$tmp = Join-Path ([System.IO.Path]::GetTempPath()) "botask-$Asset"
Write-Host "Downloading $Url"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
Invoke-WebRequest -Uri $Url -OutFile $tmp -UseBasicParsing
$got = (Get-FileHash -Algorithm SHA256 $tmp).Hash.ToLower()
if ($got -ne $Sha256) {
    Remove-Item $tmp -Force
    throw "SHA-256 mismatch for $Asset (got $got)"
}

$x = Join-Path ([System.IO.Path]::GetTempPath()) "botask-llama-$Tag"
if (Test-Path $x) { Remove-Item -Recurse -Force $x }
Expand-Archive -Path $tmp -DestinationPath $x
$server = Get-ChildItem $x -Recurse -Filter 'llama-server.exe' | Select-Object -First 1
if (-not $server) { throw "llama-server.exe not found in $Asset" }

if (Test-Path $dlls) { Remove-Item -Recurse -Force $dlls }
New-Item -ItemType Directory -Force $dlls | Out-Null
Copy-Item $server.FullName $exe -Force
# only what llama-server needs: the other tools' *-impl.dll and the RPC backend stay out
Get-ChildItem $server.DirectoryName -Filter '*.dll' |
    Where-Object { ($_.Name -notlike '*-impl.dll' -or $_.Name -eq 'llama-server-impl.dll') -and $_.Name -ne 'ggml-rpc.dll' } |
    Copy-Item -Destination $dlls -Force
# the license travels with the binaries
Get-ChildItem $x -Recurse -Filter 'LICENSE*' | Select-Object -First 1 | Copy-Item -Destination (Join-Path $dlls 'LICENSE-llama.cpp.txt') -ErrorAction SilentlyContinue
Set-Content -Path $stamp -Value $Tag -Encoding ascii
Remove-Item -Recurse -Force $x, $tmp
Write-Host "llama.cpp $Tag ready: $exe (+ $((Get-ChildItem $dlls -Filter *.dll).Count) DLLs)"
