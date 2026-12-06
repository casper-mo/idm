import { useState } from "react";
import { api, PRESETS, type ErrorCode, type Job } from "@/lib/api";
import { cn, formatBytes, formatEta } from "@/lib/utils";
import type { Live } from "@/stores/jobs";

const ERROR_TEXT: Record<ErrorCode, string> = {
  login_required: "This link needs a login. Import cookies for this site in Settings → Accounts, then retry.",
  unavailable: "The video is private, removed or not available.",
  extractor_outdated: "The site changed. The download engine needs an update.",
  network: "Network problem. Check your connection and try again.",
  disk: "Couldn't write to the folder (full disk or no permission).",
  unknown: "Download failed.",
};

const STATUS_TEXT: Record<Job["status"], string> = {
  queued: "Waiting",
  downloading: "Downloading",
  merging: "Merging video and audio…",
  done: "Done",
  failed: "Failed",
  paused: "Paused",
  canceled: "Canceled",
};

const btn = "rounded-md px-2 py-1 text-xs font-medium hover:bg-neutral-100 dark:hover:bg-neutral-800";

export function JobRow({ job, live }: { job: Job; live?: Live }) {
  const [actionError, setActionError] = useState<string | null>(null);
  const run = (p: Promise<void>) => {
    setActionError(null);
    p.catch((e) => setActionError(String(e)));
  };

  const fraction = live?.fraction ?? job.progress;
  const pct = Math.round(fraction * 100);
  const preset = PRESETS.find((p) => p.value === job.preset)?.label;
  const active = job.status === "downloading" || job.status === "merging";
  const showBar = active || job.status === "paused" || job.status === "queued";
  const size = live?.totalBytes ?? job.bytesTotal;

  return (
    <li className="rounded-xl border border-neutral-200 bg-white p-4 dark:border-neutral-800 dark:bg-neutral-900">
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0">
          <p className="truncate font-medium" title={job.title ?? job.url}>
            {job.title ?? job.url}
          </p>
          <p className="mt-0.5 text-xs text-neutral-500">
            {STATUS_TEXT[job.status]} · {preset}
            {job.batchKind === "playlist" && ` · ${job.batchTitle ?? "Playlist"} #${job.playlistIndex ?? ""}`}
            {size ? ` · ${formatBytes(size)}` : ""}
          </p>
        </div>
        <div className="flex shrink-0 gap-1 text-blue-600 dark:text-blue-400">
          {active && (
            <button className={btn} onClick={() => run(api.pauseJob(job.id))}>
              Pause
            </button>
          )}
          {job.status === "paused" && (
            <button className={btn} onClick={() => run(api.resumeJob(job.id))}>
              Resume
            </button>
          )}
          {(job.status === "failed" || job.status === "canceled") && (
            <button className={btn} onClick={() => run(api.retryJob(job.id))}>
              Retry
            </button>
          )}
          {job.status === "done" && !job.filePath && job.errorDetail && (
            <span className="px-2 py-1 text-xs text-neutral-500">{job.errorDetail}</span>
          )}
          {job.status === "done" && job.filePath && (
            <>
              <button className={btn} onClick={() => run(api.openFile(job.id))}>
                Open
              </button>
              <button className={btn} onClick={() => run(api.revealInFolder(job.id))}>
                Show in folder
              </button>
            </>
          )}
          {(active || job.status === "queued" || job.status === "paused") && (
            <button className={cn(btn, "text-neutral-500")} onClick={() => run(api.cancelJob(job.id))}>
              Cancel
            </button>
          )}
          {(job.status === "failed" || job.status === "canceled" || job.status === "done") && (
            <button className={cn(btn, "text-neutral-500")} onClick={() => run(api.removeJob(job.id))}>
              Remove
            </button>
          )}
        </div>
      </div>

      {showBar && (
        <div className="mt-3">
          <div className="h-2 overflow-hidden rounded-full bg-neutral-200 dark:bg-neutral-800">
            <div
              className={cn(
                "h-full rounded-full transition-[width] duration-200",
                active ? "bg-blue-600" : "bg-neutral-400",
                job.status === "merging" && "animate-pulse",
              )}
              style={{ width: `${pct}%` }}
            />
          </div>
          {job.status === "downloading" && (
            <p className="mt-1 flex justify-between text-xs text-neutral-500 tabular-nums">
              <span>{pct}%</span>
              <span>
                {live?.speedBps ? `${formatBytes(live.speedBps)}/s` : ""} {formatEta(live?.etaS)}
              </span>
            </p>
          )}
        </div>
      )}

      {job.status === "queued" && job.errorDetail && (
        <p className="mt-2 text-xs text-amber-600 dark:text-amber-400">{job.errorDetail}</p>
      )}

      {actionError && <p className="mt-2 text-xs text-red-600">{actionError}</p>}

      {job.status === "failed" && (
        <div className="mt-2 text-sm text-red-700 dark:text-red-300">
          <p>{ERROR_TEXT[job.errorCode ?? "unknown"]}</p>
          {job.errorDetail && (
            <p className="mt-1 break-words text-xs text-neutral-500" dir="ltr">
              {job.errorDetail}
            </p>
          )}
        </div>
      )}
    </li>
  );
}
