import { useEffect, useState } from "react";
import { api, type EngineStatus } from "@/lib/api";
import { sortedJobs, useJobs } from "@/stores/jobs";
import { useSettings } from "@/stores/settings";
import { AddBar, field } from "@/components/AddBar";
import { JobRow } from "@/components/JobRow";
import { AccountsSettings } from "@/components/AccountsSettings";

export default function App() {
  const { jobs, live, load, upsert, remove, applyProgress } = useJobs();
  const { settings, load: loadSettings, update } = useSettings();
  const [engine, setEngine] = useState<EngineStatus | null>(null);
  const [showSettings, setShowSettings] = useState(false);

  useEffect(() => {
    const subs = [api.onJob(upsert), api.onJobRemoved(remove), api.onProgress(applyProgress)];
    load();
    loadSettings();
    api.engineStatus().then(setEngine).catch(() => {});
    return () => {
      subs.forEach((p) => p.then((unlisten) => unlisten()));
    };
  }, [load, loadSettings, upsert, remove, applyProgress]);

  const list = sortedJobs(jobs);
  const anyPaused = list.some((j) => j.status === "paused");
  const anyRunning = list.some((j) => j.status === "downloading" || j.status === "queued");

  return (
    <div className="flex h-screen flex-col">
      <header className="border-b border-neutral-200 bg-white px-6 py-4 dark:border-neutral-800 dark:bg-neutral-900">
        <div className="mb-3 flex items-center justify-between">
          <h1 className="text-lg font-semibold">IDM</h1>
          <button onClick={() => setShowSettings((v) => !v)} className="text-sm text-blue-600 hover:underline">
            {showSettings ? "Back to downloads" : "Settings"}
          </button>
        </div>
        <AddBar />
      </header>

      <main className="flex-1 overflow-y-auto px-6 py-4">
        {showSettings ? (
          <AccountsSettings />
        ) : (
        <>
        <div className="mb-3 flex items-center gap-3">
          <h2 className="flex-1 text-sm font-semibold text-neutral-500">Queue</h2>
          {anyRunning && (
            <button onClick={() => api.pauseAll()} className="text-xs text-blue-600 hover:underline">
              Pause all
            </button>
          )}
          {anyPaused && (
            <button onClick={() => api.resumeAll()} className="text-xs text-blue-600 hover:underline">
              Resume all
            </button>
          )}
          {settings && (
            <label className="flex items-center gap-1 text-xs text-neutral-500">
              At once
              <select
                className={`${field} py-1`}
                value={settings.maxConcurrent}
                onChange={(e) => update({ maxConcurrent: Number(e.target.value) })}
              >
                {[1, 2, 3, 4, 5].map((n) => (
                  <option key={n}>{n}</option>
                ))}
              </select>
            </label>
          )}
        </div>
        {list.length === 0 ? (
          <p className="mt-16 text-center text-sm text-neutral-500">
            Paste a link above to start a download.
          </p>
        ) : (
          <ul className="space-y-3">
            {list.map((j) => (
              <JobRow key={j.id} job={j} live={live[j.id]} />
            ))}
          </ul>
        )}
        </>
        )}
      </main>

      <footer
        className="border-t border-neutral-200 px-6 py-2 text-xs text-neutral-500 dark:border-neutral-800"
        dir="ltr"
      >
        {engine == null
          ? "Checking engine…"
          : engine.ytdlpVersion
            ? `yt-dlp ${engine.ytdlpVersion} · ffmpeg ${engine.ffmpegVersion ?? "missing"}`
            : `yt-dlp not found in ${engine.binDir}. Run: npm run fetch-binaries`}
      </footer>
    </div>
  );
}
