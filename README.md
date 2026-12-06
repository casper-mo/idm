# IDM

A Windows desktop app for downloading videos from YouTube (links and playlists), Facebook, Instagram and TikTok. It's built with Tauri v2 (Rust) + React + TypeScript, on top of [yt-dlp](https://github.com/yt-dlp/yt-dlp) and ffmpeg.

For personal use: downloading may break a platform's terms of service.

## Status

**M1 – Walking skeleton** ✅ Paste a link, pick a folder and a preset, and watch live progress.

Next up is M2: a SQLite-backed queue with pause, resume and retry. See the plan doc for the full roadmap.

## Prerequisites (Windows)

- Visual Studio C++ Build Tools ("Desktop development with C++")
- Rust with the MSVC toolchain: `rustup default stable-msvc`
- Node.js 20+ and Git
- WebView2 (ships with Windows 10/11)

## Run it

```powershell
npm install
npm run fetch-binaries   # downloads yt-dlp.exe, ffmpeg.exe, ffprobe.exe into src-tauri/binaries/
npm run tauri dev
```

The first `tauri dev` compiles the Rust dependencies, which takes a few minutes. After that it's incremental.

## Build an installer

```powershell
npm run tauri build      # -> src-tauri/target/release/bundle/nsis/IDM_0.1.0_x64-setup.exe
```

## Tests

```powershell
cd src-tauri; cargo test
```

## Layout

```text
src/                 React UI (Vite, Tailwind v4, Zustand)
  lib/api.ts         typed wrappers around Tauri commands and events
  stores/jobs.ts     mirror of job state reported by Rust
  components/        AddBar, JobRow
src-tauri/src/
  commands.rs        #[tauri::command] layer
  jobs.rs            spawns yt-dlp, parses output, emits job:progress / job:status
  ytdlp/args.rs      presets and the argument list
  ytdlp/progress.rs  parses IDMP / IDMT / IDMF output lines
  ytdlp/errors.rs    stderr -> error code
scripts/fetch-binaries.ps1
```
