import { useState } from "react";
import { useTranslation } from "react-i18next";
import { api, type Job } from "@/lib/api";
import { cn, formatBytes, formatEta } from "@/lib/utils";
import type { Live } from "@/stores/jobs";
import { useEngine } from "@/stores/engine";
import { card } from "@/components/ui";

const btn = "rounded-md px-2 py-1 text-xs font-medium hover:bg-neutral-100 dark:hover:bg-neutral-800";

export function JobRow({ job, live }: { job: Job; live?: Live }) {
  const { t } = useTranslation();
  const [actionError, setActionError] = useState<string | null>(null);
  const updateEngine = useEngine((s) => s.update);
  const run = (p: Promise<void>) => {
    setActionError(null);
    p.catch((e) => setActionError(String(e)));
  };

  const fraction = live?.fraction ?? job.progress;
  const pct = Math.round(fraction * 100);
  const active = job.status === "downloading" || job.status === "merging";
  const showBar = active || job.status === "paused" || job.status === "queued";
  const size = live?.totalBytes ?? job.bytesTotal;
  const eta = formatEta(live?.etaS);

  return (
    <li className={`${card} p-4`}>
      <div className="flex items-start justify-between gap-3">
        <div className="flex min-w-0 gap-3">
          {job.thumbnailUrl && (
            <img src={job.thumbnailUrl} alt="" className="h-10 w-16 shrink-0 rounded object-cover" loading="lazy" />
          )}
          <div className="min-w-0">
            <p className="truncate font-medium" title={job.title ?? job.url}>
              <bdi>{job.title ?? job.url}</bdi>
            </p>
            <p className="mt-0.5 truncate text-xs text-neutral-500">
              {t(`status.${job.status}`)} · {t(`presets.${job.preset}`)}
              {size ? ` · ${formatBytes(size)}` : ""}
              {job.batchKind === "playlist" && (
                <>
                  {" · "}
                  <bdi>{job.batchTitle ?? t("preview.playlist")}</bdi> #{job.playlistIndex ?? ""}
                </>
              )}
            </p>
          </div>
        </div>
        <div className="flex shrink-0 gap-1 text-blue-600 dark:text-blue-400">
          {active && (
            <button className={btn} onClick={() => run(api.pauseJob(job.id))}>
              {t("job.pause")}
            </button>
          )}
          {job.status === "paused" && (
            <button className={btn} onClick={() => run(api.resumeJob(job.id))}>
              {t("job.resume")}
            </button>
          )}
          {(job.status === "failed" || job.status === "canceled") && (
            <button className={btn} onClick={() => run(api.retryJob(job.id))}>
              {t("job.retry")}
            </button>
          )}
          {job.status === "done" && !job.filePath && (
            <span className="px-2 py-1 text-xs text-neutral-500">{t("job.alreadyDownloaded")}</span>
          )}
          {job.status === "done" && job.filePath && (
            <>
              <button className={btn} onClick={() => run(api.openFile(job.id))}>
                {t("job.open")}
              </button>
              <button className={btn} onClick={() => run(api.revealInFolder(job.id))}>
                {t("job.showInFolder")}
              </button>
            </>
          )}
          {(active || job.status === "queued" || job.status === "paused") && (
            <button className={cn(btn, "text-neutral-500")} onClick={() => run(api.cancelJob(job.id))}>
              {t("job.cancel")}
            </button>
          )}
          {(job.status === "failed" || job.status === "canceled" || job.status === "done") && (
            <button className={cn(btn, "text-neutral-500")} onClick={() => run(api.removeJob(job.id))}>
              {t("job.remove")}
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
                {live?.speedBps ? <span dir="ltr">{formatBytes(live.speedBps)}/s</span> : null}
                {eta && ` · ${t("job.left", { time: eta })}`}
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
          <p>{t(`errors.${job.errorCode ?? "unknown"}`)}</p>
          {job.errorCode === "extractor_outdated" && (
            <button
              className="mt-1 text-xs font-medium text-blue-600 hover:underline"
              onClick={() =>
                run(
                  updateEngine().then(async (u) => {
                    if (u.state === "failed") throw new Error(u.message ?? "update failed");
                    await api.retryJob(job.id);
                  }),
                )
              }
            >
              {t("job.updateEngine")}
            </button>
          )}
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
