// The only place that talks to Rust. Components import from here, never
// from @tauri-apps/api directly.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type Preset = "best_compat" | "max" | "p1080" | "p720" | "p480" | "audio_mp3";

export const PRESETS: { value: Preset; label: string }[] = [
  { value: "best_compat", label: "Best (compatible MP4)" },
  { value: "max", label: "Max quality (4K, MKV)" },
  { value: "p1080", label: "1080p" },
  { value: "p720", label: "720p" },
  { value: "p480", label: "480p" },
  { value: "audio_mp3", label: "Audio only (MP3)" },
];

/** Short labels for keys and the engraved subtitle line. */
export const PRESET_SHORT: Record<Preset, string> = {
  best_compat: "BEST MP4",
  max: "4K",
  p1080: "1080p",
  p720: "720p",
  p480: "480p",
  audio_mp3: "MP3",
};

export type JobStatus =
  | "queued"
  | "downloading"
  | "merging"
  | "done"
  | "failed"
  | "paused"
  | "canceled";

export type ErrorCode =
  | "login_required"
  | "unavailable"
  | "extractor_outdated"
  | "network"
  | "disk"
  | "unknown";

/** Mirrors `model::Job` in Rust. */
export interface Job {
  id: string;
  batchId: string;
  batchTitle: string | null;
  batchKind: string;
  platform: string;
  url: string;
  videoId: string | null;
  title: string | null;
  playlistIndex: number | null;
  indexWidth: number;
  durationS: number | null;
  thumbnailUrl: string | null;
  preset: Preset;
  status: JobStatus;
  progress: number;
  bytesTotal: number | null;
  filePath: string | null;
  errorCode: ErrorCode | null;
  errorDetail: string | null;
  attempts: number;
  position: number;
  outputDir: string;
  createdAt: number;
  finishedAt: number | null;
  subtitles: boolean;
  /** null = not fetched (yet); [] = none available. */
  subtitleFiles: SubtitleFile[] | null;
  subtitleError: string | null;
}

export interface SubtitleFile {
  lang: string;
  auto: boolean;
  path: string;
}

/** Languages offered in Settings → Subtitles (two-letter codes yt-dlp and players understand). */
export const SUBTITLE_LANGS = ["ar", "en", "fr", "de", "es", "tr", "it", "pt", "ru", "ur", "fa", "id"] as const;

export interface NewJob {
  url: string;
  videoId?: string | null;
  title?: string | null;
  playlistIndex?: number | null;
  durationS?: number | null;
  thumbnailUrl?: string | null;
}

export interface ProbeEntry {
  url: string;
  videoId: string | null;
  title: string | null;
  durationS: number | null;
  thumbnailUrl: string | null;
  playlistIndex: number | null;
  alreadyDownloaded: boolean;
}

export interface ProbeResult {
  platform: string;
  kind: "single" | "playlist";
  title: string | null;
  entries: ProbeEntry[];
  targetDir: string;
}

export interface AddBatchRequest {
  sourceUrl: string;
  outputDir: string;
  preset: Preset;
  kind: "single" | "playlist";
  title: string | null;
  playlistCount: number | null;
  /** The CC key. */
  subtitles: boolean;
  entries: NewJob[];
}

export interface ProgressEvent {
  id: string;
  fraction: number | null;
  downloadedBytes: number | null;
  totalBytes: number | null;
  speedBps: number | null;
  etaS: number | null;
}

/** Mirrors `model::Settings` in Rust. */
export interface Settings {
  outputDir: string | null;
  defaultPreset: Preset;
  maxConcurrent: number;
  language: string;
  notifications: boolean;
  clipboardWatch: boolean;
  minimizeToTray: boolean;
  autoUpdateEngine: boolean;
  firefoxCookies: boolean;
  subtitles: boolean;
  subtitleLangs: string[];
  embedSubtitles: boolean;
  engineLastCheck: number | null;
}

export type Platform = "youtube" | "facebook" | "instagram" | "tiktok";

export interface CookieInfo {
  platform: Platform;
  importedAt: number;
}

export interface EngineStatus {
  ytdlpVersion: string | null;
  ffmpegVersion: string | null;
  binDir: string;
  ytdlpPath: string | null;
  selfUpdating: boolean;
}

export interface EngineUpdate {
  state: "checking" | "updated" | "up_to_date" | "failed";
  version: string | null;
  message: string | null;
}

export const api = {
  probeUrl: (url: string, outputDir: string) => invoke<ProbeResult>("probe_url", { url, outputDir }),
  addBatch: (req: AddBatchRequest) => invoke<string[]>("add_batch", { req }),
  listJobs: (history: boolean) => invoke<Job[]>("list_jobs", { history }),
  pauseJob: (id: string) => invoke<void>("pause_job", { id }),
  resumeJob: (id: string) => invoke<void>("resume_job", { id }),
  retryJob: (id: string) => invoke<void>("retry_job", { id }),
  cancelJob: (id: string) => invoke<void>("cancel_job", { id }),
  removeJob: (id: string) => invoke<void>("remove_job", { id }),
  retrySubtitles: (id: string) => invoke<void>("retry_subtitles", { id }),
  pauseAll: () => invoke<void>("pause_all"),
  resumeAll: () => invoke<void>("resume_all"),
  clearHistory: () => invoke<void>("clear_history"),
  getSettings: () => invoke<Settings>("get_settings"),
  setSettings: (settings: Settings) => invoke<Settings>("set_settings", { settings }),
  openFile: (id: string) => invoke<void>("open_file", { id }),
  revealInFolder: (id: string) => invoke<void>("reveal_in_folder", { id }),
  engineStatus: () => invoke<EngineStatus>("engine_status"),
  updateEngine: () => invoke<EngineUpdate>("update_engine"),
  onEngineUpdate: (cb: (e: EngineUpdate) => void): Promise<UnlistenFn> =>
    listen<EngineUpdate>("engine:update", (e) => cb(e.payload)),
  importCookies: (platform: Platform, filePath: string) =>
    invoke<CookieInfo[]>("import_cookies", { platform, filePath }),
  listCookies: () => invoke<CookieInfo[]>("list_cookies"),
  removeCookies: (platform: Platform) => invoke<CookieInfo[]>("remove_cookies", { platform }),

  onJob: (cb: (j: Job) => void): Promise<UnlistenFn> =>
    listen<Job>("job:updated", (e) => cb(e.payload)),
  onJobRemoved: (cb: (id: string) => void): Promise<UnlistenFn> =>
    listen<string>("job:removed", (e) => cb(e.payload)),
  onProgress: (cb: (e: ProgressEvent) => void): Promise<UnlistenFn> =>
    listen<ProgressEvent>("job:progress", (e) => cb(e.payload)),
};
