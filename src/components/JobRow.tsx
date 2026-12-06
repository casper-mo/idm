import { useState } from "react";
import { api, PRESETS, type ErrorCode } from "@/lib/api";
import { cn, formatBytes, formatEta } from "@/lib/utils";
import type { Job } from "@/stores/jobs";

const ERROR_TEXT: Record<ErrorCode, string> = {
  login_required: "This link needs a login. Cookie import arrives in a later version.",
  unavailable: "The video is private, removed or not available.",
  extractor_outdated: "The site changed. The download engine needs an update.",
  network: "Network problem. Check your connection and try again.",
  disk: "Couldn't write to the folder (full disk or no permission).",
  unknown: "Download failed.",
};

const STATUS_TEXT: Record<Job["status"], string> = {
  starting: "Starting…",
  downloading: "Downloading",
  merging: "Merging video and audio…",
  done: "Done",
  failed: "Failed",
};

export function JobRow({ job }: { job: Job }) {
  const pct = Math.round((job.fraction ?? 0) * 100);
  const preset = PRESETS.find((p) => p.value === job.preset)?.label;
  const [actionError, setActionError] = useState<string | null>(null);
  const run = (p: Promise<void>) => {
    setActionError(null);
    p.catch((e) => setActionError(String(e)));
  };
  const active = job.status === "starting" || job.status === "downloading" || job.status === "merging";

  return (
    <li className="rounded-xl border border-neutral-200 bg-white p-4 dark:border-neutral-800 dark:bg-neutral-900">
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0">
          <p className="truncate font-medium" title={job.title ?? job.url}>
            {job.title ?? job.url}
          </p>
          <p className="mt-0.5 text-xs text-neutral-500">
            {STATUS_TEXT[job.status]} · {preset}
            {job.status === "downloading" && job.totalBytes ? ` · ${formatBytes(job.totalBytes)}` : ""}
          </p>
        </div>
        {job.status === "done" && job.filePath && (
          <div className="flex shrink-0 gap-2 text-sm">
            <button className="text-blue-600 hover:underline" onClick={() => run(api.openFile(job.filePath!))}>
              Open
            </button>
            <button className="text-blue-600 hover:underline" onClick={() => run(api.revealInFolder(job.filePath!))}>
              Show in folder
            </button>
          </div>
        )}
      </div>

      {active && (
        <div className="mt-3">
          <div className="h-2 overflow-hidden rounded-full bg-neutral-200 dark:bg-neutral-800">
            <div
              className={cn(
                "h-full rounded-full bg-blue-600 transition-[width] duration-200",
                job.status === "merging" && "animate-pulse",
                job.fraction == null && "w-1/3 animate-pulse",
              )}
              style={job.fraction != null ? { width: `${pct}%` } : undefined}
            />
          </div>
          {job.status === "downloading" && (
            <p className="mt-1 flex justify-between text-xs text-neutral-500 tabular-nums">
              <span>{job.fraction != null ? `${pct}%` : ""}</span>
              <span>
                {job.speedBps ? `${formatBytes(job.speedBps)}/s` : ""} {formatEta(job.etaS)}
              </span>
            </p>
          )}
        </div>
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
