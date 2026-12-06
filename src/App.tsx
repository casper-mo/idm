import { useEffect, useState } from "react";
import { api, type EngineStatus } from "@/lib/api";
import { useJobs } from "@/stores/jobs";
import { AddBar } from "@/components/AddBar";
import { JobRow } from "@/components/JobRow";

export default function App() {
  const { jobs, applyProgress, applyStatus, clearFinished } = useJobs();
  const [engine, setEngine] = useState<EngineStatus | null>(null);

  useEffect(() => {
    const subs = [api.onProgress(applyProgress), api.onStatus(applyStatus)];
    api.engineStatus().then(setEngine).catch(() => {});
    return () => {
      subs.forEach((p) => p.then((unlisten) => unlisten()));
    };
  }, [applyProgress, applyStatus]);

  const hasFinished = jobs.some((j) => j.status === "done" || j.status === "failed");

  return (
    <div className="flex h-screen flex-col">
      <header className="border-b border-neutral-200 bg-white px-6 py-4 dark:border-neutral-800 dark:bg-neutral-900">
        <h1 className="mb-3 text-lg font-semibold">IDM</h1>
        <AddBar />
      </header>

      <main className="flex-1 overflow-y-auto px-6 py-4">
        <div className="mb-3 flex items-center justify-between">
          <h2 className="text-sm font-semibold text-neutral-500">Downloads</h2>
          {hasFinished && (
            <button onClick={clearFinished} className="text-xs text-neutral-500 hover:underline">
              Clear finished
            </button>
          )}
        </div>
        {jobs.length === 0 ? (
          <p className="mt-16 text-center text-sm text-neutral-500">
            Paste a link above to start a download.
          </p>
        ) : (
          <ul className="space-y-3">
            {jobs.map((j) => (
              <JobRow key={j.id} job={j} />
            ))}
          </ul>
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
