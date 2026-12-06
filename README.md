# IDM

A Windows desktop app for downloading videos from YouTube (links and whole playlists), Facebook, Instagram and TikTok into a folder you choose. It's built with Tauri v2 (Rust) + React + TypeScript, on top of [yt-dlp](https://github.com/yt-dlp/yt-dlp) and ffmpeg.

It's for personal use: downloading may break a platform's terms of service.

## Features

- **Paste a link, preview, download.** Playlists show a checklist with thumbnails, and items you already have start unticked.
- **Organised folders.** Each playlist gets its own folder, with numbered files such as `07 - Title [id].mp4`.
- **Presets:** Best (compatible MP4), Max quality (4K, MKV), 1080p, 720p, 480p and Audio (MP3).
- **A queue that survives restarts.** Up to 5 downloads run in parallel, with pause, resume, cancel and retry. Network errors retry automatically.
- **Logins for Instagram, Facebook and TikTok.** Import a cookies.txt file per site, or read your Firefox login.
- **Arabic and English,** with a full right-to-left layout.
- **History, clipboard detection, notifications** and keeping downloads running in the tray.
- **yt-dlp updates itself** at most once a day. The app updates itself from GitHub Releases.

## Development (Windows)

Prerequisites: the Visual Studio C++ Build Tools, Rust (`rustup default stable-msvc`), Node.js 20+ and Git.

```powershell
npm install
npm run fetch-binaries   # yt-dlp.exe, ffmpeg.exe, ffprobe.exe -> src-tauri/binaries/
npm run tauri dev
```

Tests: `cd src-tauri; cargo test`. CI runs them on every push (`.github/workflows/ci.yml`).

### Where things live

| What | Where |
| --- | --- |
| Queue, history, settings | `%LOCALAPPDATA%\com.caspermo.idm\idm.db` (SQLite) |
| Self-updating yt-dlp | `%LOCALAPPDATA%\com.caspermo.idm\bin\yt-dlp.exe` |
| Imported cookies | `%LOCALAPPDATA%\com.caspermo.idm\cookies\<site>.txt` |
| Skip list per folder | `<download folder>\.idm-archive.txt` |

## Releases and auto-update

Pushing a `v*` tag runs `.github/workflows/release.yml`. It builds the NSIS installer (per-user, no admin) and publishes a GitHub Release with the signed `latest.json` that installed apps check on launch.

One-time setup:

1. Generate the updater signing key, and keep the private key safe:
   ```powershell
   npm run tauri signer generate -- -w "$env:USERPROFILE\.tauri\idm.key"
   ```
2. Paste the **public** key printed by that command into `src-tauri/tauri.conf.json` → `plugins.updater.pubkey`.
3. In the GitHub repo, go to Settings → Secrets → Actions and add `TAURI_SIGNING_PRIVATE_KEY` (the contents of `idm.key`) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
4. Bump the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`, then tag:
   ```powershell
   git tag v0.2.0; git push origin v0.2.0
   ```

The update check downloads `https://github.com/casper-mo/idm/releases/latest/download/latest.json` without signing in, so **releases must be public**. Either make this repo public, or publish releases to a separate public repo and change `endpoints`.

The installer isn't code-signed, so Windows SmartScreen shows "Windows protected your PC" on first install. Click **More info → Run anyway**.

## Layout

```text
src/                       React UI (Vite, Tailwind v4, Zustand, i18next)
  lib/api.ts               typed wrappers for every Tauri command and event
  stores/                  jobs (mirror of the Rust queue), settings, engine, draft
  components/              AddBar, Preview, QueueTab, HistoryTab, SettingsTab, …
  i18n/{en,ar}.json
src-tauri/src/
  lib.rs                   app setup, plugins, close-to-tray
  commands.rs              #[tauri::command] layer
  scheduler.rs             the queue: slots, state machine, pause/cancel, retries
  db.rs                    SQLite schema + migrations + queries
  engine.rs                self-updating yt-dlp
  cookies.rs, notify.rs, tray.rs
  ytdlp/                   args (presets), probe (playlists), progress parser,
                           errors (stderr -> code), process (spawn / kill tree)
scripts/fetch-binaries.ps1
```
