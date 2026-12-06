import { useState } from "react";
import { useTranslation } from "react-i18next";
import { api, PRESET_SHORT, type Job } from "@/lib/api";
import { cn, formatBytes, formatEta, textDir } from "@/lib/utils";
import type { Live } from "@/stores/jobs";
import { useEngine } from "@/stores/engine";
import { Meter } from "@/components/deck/Meter";
import { CloseIcon, PauseIcon, PlayIcon, RetryIcon, StopIcon } from "@/components/deck/Icons";

const LAMP: Record<Job["status"], string> = {
  queued: "",
  downloading: "lamp-rec",
  merging: "lamp-rec",
  paused: "lamp-amber",
  done: "lamp-ok",
  failed: "lamp-fault",
  canceled: "",
};

/** One "tape slot": status lamp, title, LED meter with readout, transport keys. */
export function JobRow({ job, live }: { job: Job; live?: Live }) {
  const { t } = useTranslation();
  const [actionError, setActionError] = useState<string | null>(null);
  const updateEngine = useEngine((s) => s.update);
  const run = (p: Promise<void>) => {
    setActionError(null);
    p.catch((e) => setActionError(String(e)));
  };

  const active = job.status === "downloading" || job.status === "merging";
  const fraction = job.status === "done" ? 1 : (live?.fraction ?? job.progress);
  const pct = Math.round(fraction * 100);
  const size = live?.totalBytes ?? job.bytesTotal;
  const eta = formatEta(live?.etaS);

  const sub = [
    t(`platforms.${job.platform}`, { defaultValue: job.platform }),
    job.batchKind === "playlist" ? t("job.playlistItem", { n: job.playlistIndex ?? "" }) : null,
    PRESET_SHORT[job.preset],
    size ? formatBytes(size) : null,
  ].filter(Boolean);

  // Left half of the LCD readout, right half.
  let left: string;
  let right = "";
  let variant: "amber" | "ok" | "fault" = "amber";
  switch (job.status) {
    case "downloading":
      left = `${pct}%`;
      right = [live?.speedBps ? `${formatBytes(live.speedBps)}/s` : null, eta || null].filter(Boolean).join(" · ");
      break;
    case "merging":
      left = t("status.merging");
      break;
    case "paused":
      left = `${pct}% · ${t("status.paused")}`;
      break;
    case "queued":
      left = t("status.queued");
      right = job.errorDetail ?? "";
      break;
    case "done":
      left = job.filePath ? t("status.done") : t("job.alreadyDownloaded");
      right = size ? formatBytes(size) : "";
      variant = "ok";
      break;
    case "failed":
      left = t(`errorsShort.${job.errorCode ?? "unknown"}`);
      variant = "fault";
      break;
    default:
      left = t("status.canceled");
  }

  return (
    <li className="plate grid grid-cols-[14px_minmax(0,1fr)] items-center gap-x-4 gap-y-2 px-4 py-3 md:grid-cols-[14px_minmax(0,1fr)_240px_auto]">
      <span className={cn("lamp", LAMP[job.status])} aria-hidden />

      <div className="min-w-0">
        <p className="truncate text-[14px] font-semibold" title={job.title ?? job.url}>
          <bdi dir={textDir(job.title)}>{job.title ?? job.url}</bdi>
        </p>
        <p className="engrave mt-0.5 truncate">{sub.join(" · ")}</p>
      </div>

      <div
        className={cn(
          "lcd col-start-2 px-2 py-1.5 md:col-start-auto",
          variant === "fault" && "text-[var(--fault)] [text-shadow:none]",
          variant === "ok" && "text-[var(--ok)] [text-shadow:none]",
        )}
      >
        <Meter fraction={job.status === "merging" ? null : fraction} variant={variant} />
        <div className="mt-1 flex justify-between gap-2 text-xs">
          <span className="truncate" title={left}>
            {left}
          </span>
          {right && (
            <span className="shrink-0 truncate" dir="ltr">
              {right}
            </span>
          )}
        </div>
      </div>

      <div className="col-start-2 flex justify-end gap-1.5 md:col-start-auto">
        {active && (
          <button className="key key-icon" onClick={() => run(api.pauseJob(job.id))} title={t("job.pause")} aria-label={t("job.pause")}>
            <PauseIcon />
          </button>
        )}
        {job.status === "paused" && (
          <button className="key key-icon" onClick={() => run(api.resumeJob(job.id))} title={t("job.resume")} aria-label={t("job.resume")}>
            <PlayIcon />
          </button>
        )}
        {(job.status === "failed" || job.status === "canceled") && (
          <button className="key key-icon" onClick={() => run(api.retryJob(job.id))} title={t("job.retry")} aria-label={t("job.retry")}>
            <RetryIcon />
          </button>
        )}
        {job.status === "failed" && job.errorCode === "extractor_outdated" && (
          <button
            className="key"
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
        {job.status === "done" && job.filePath && (
          <>
            <button className="key" onClick={() => run(api.openFile(job.id))}>
              {t("job.open")}
            </button>
            <button className="key" onClick={() => run(api.revealInFolder(job.id))}>
              {t("job.showInFolder")}
            </button>
          </>
        )}
        {(active || job.status === "queued" || job.status === "paused") && (
          <button className="key key-icon" onClick={() => run(api.cancelJob(job.id))} title={t("job.cancel")} aria-label={t("job.cancel")}>
            <StopIcon />
          </button>
        )}
        {(job.status === "failed" || job.status === "canceled" || job.status === "done") && (
          <button className="key key-icon" onClick={() => run(api.removeJob(job.id))} title={t("job.remove")} aria-label={t("job.remove")}>
            <CloseIcon />
          </button>
        )}
      </div>

      {job.status === "failed" && (
        <p className="col-start-2 text-[13px] md:col-span-3">
          {t(`errors.${job.errorCode ?? "unknown"}`)}
          {job.errorDetail && (
            <span className="ms-2 text-xs text-[var(--engrave)]" dir="ltr" title={job.errorDetail}>
              ({job.errorDetail})
            </span>
          )}
        </p>
      )}
      {job.status === "done" && job.subtitles && job.filePath && (
        <p className="col-start-2 flex items-center gap-2 text-xs md:col-span-3">
          <span className="font-read rounded bg-[var(--latch)] px-1.5 py-0.5 text-[var(--amber)]">CC</span>
          {job.subtitleError ? (
            <>
              <span className="text-[var(--rec)]">{t("subs.unavailable")}</span>
              <span className="truncate text-[var(--engrave)]" title={job.subtitleError}>
                {job.subtitleError}
              </span>
              <button className="key min-h-6 px-2" onClick={() => run(api.retrySubtitles(job.id))}>
                {t("subs.retry")}
              </button>
            </>
          ) : job.subtitleFiles == null ? (
            <span className="text-[var(--engrave)]">{t("subs.fetching")}</span>
          ) : job.subtitleFiles.length === 0 ? (
            <span className="text-[var(--engrave)]">{t("subs.none")}</span>
          ) : (
            <span className="font-read tracking-wider" dir="ltr">
              {job.subtitleFiles.map((f) => `${f.lang.toUpperCase()}${f.auto ? ` (${t("subs.auto")})` : ""}`).join(" · ")}
            </span>
          )}
        </p>
      )}

      {actionError && <p className="col-start-2 text-xs text-[var(--rec)] md:col-span-3">{actionError}</p>}
    </li>
  );
}
