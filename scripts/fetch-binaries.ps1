# Downloads the yt-dlp and ffmpeg sidecars into src-tauri/binaries/,
# named with the Rust target triple as Tauri's externalBin requires.
#
#   npm run fetch-binaries              # latest releases
#   npm run fetch-binaries -- -Force    # re-download even if present
#
# TODO (M6): pin versions + verify SHA-256 for reproducible release builds.

param(
  [switch]$Force
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"   # makes Invoke-WebRequest much faster

$root = Split-Path -Parent $PSScriptRoot
$binDir = Join-Path $root "src-tauri\binaries"
New-Item -ItemType Directory -Force -Path $binDir | Out-Null

# Target triple, e.g. x86_64-pc-windows-msvc
$triple = "x86_64-pc-windows-msvc"
try {
  $hostLine = (& rustc -Vv) | Where-Object { $_ -like "host:*" }
  if ($hostLine) { $triple = ($hostLine -split ":\s*")[1].Trim() }
} catch {
  Write-Warning "rustc not found; assuming $triple"
}
Write-Host "Target triple: $triple"

function Get-File($url, $dest) {
  Write-Host "Downloading $url"
  Invoke-WebRequest -Uri $url -OutFile $dest -UseBasicParsing
}

# --- yt-dlp ---------------------------------------------------------------
$ytdlp = Join-Path $binDir "yt-dlp-$triple.exe"
if ($Force -or -not (Test-Path $ytdlp)) {
  Get-File "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe" $ytdlp
} else {
  Write-Host "yt-dlp already present (use -Force to refresh)"
}

# --- ffmpeg + ffprobe (yt-dlp's own builds, patched for yt-dlp) ------------
$ffmpeg = Join-Path $binDir "ffmpeg-$triple.exe"
$ffprobe = Join-Path $binDir "ffprobe-$triple.exe"
if ($Force -or -not (Test-Path $ffmpeg) -or -not (Test-Path $ffprobe)) {
  $tmp = Join-Path ([IO.Path]::GetTempPath()) ("idm-ffmpeg-" + [guid]::NewGuid())
  New-Item -ItemType Directory -Path $tmp | Out-Null
  try {
    $zip = Join-Path $tmp "ffmpeg.zip"
    Get-File "https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip" $zip
    Expand-Archive -Path $zip -DestinationPath $tmp -Force
    $bin = Get-ChildItem -Path $tmp -Recurse -Filter "ffmpeg.exe" | Select-Object -First 1
    if (-not $bin) { throw "ffmpeg.exe not found in the archive" }
    Copy-Item $bin.FullName $ffmpeg -Force
    Copy-Item (Join-Path $bin.DirectoryName "ffprobe.exe") $ffprobe -Force
  } finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
  }
} else {
  Write-Host "ffmpeg/ffprobe already present (use -Force to refresh)"
}

Write-Host ""
Get-ChildItem $binDir -Filter *.exe | Format-Table Name, @{n = "MB"; e = { [math]::Round($_.Length / 1MB, 1) } }
Write-Host "Done. Start the app with: npm run tauri dev"
