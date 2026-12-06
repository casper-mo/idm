import { useTranslation } from "react-i18next";
import { api } from "@/lib/api";
import { sortedJobs, useJobs } from "@/stores/jobs";
import { JobRow } from "@/components/JobRow";
import { PauseIcon, PlayIcon } from "@/components/deck/Icons";

export function QueueTab() {
  const { t } = useTranslation();
  const { jobs, live, clearFinished } = useJobs();
  const list = sortedJobs(jobs);
  const anyPaused = list.some((j) => j.status === "paused");
  const anyRunning = list.some((j) => ["downloading", "merging", "queued"].includes(j.status));
  const anyFinished = list.some((j) => j.status === "done");

  return (
    <div>
      {(anyRunning || anyPaused || anyFinished) && (
        <div className="mb-2.5 flex justify-end gap-2">
          {anyRunning && (
            <button className="key" onClick={() => api.pauseAll()}>
              <PauseIcon /> {t("queue.pauseAll")}
            </button>
          )}
          {anyPaused && (
            <button className="key" onClick={() => api.resumeAll()}>
              <PlayIcon /> {t("queue.resumeAll")}
            </button>
          )}
          {anyFinished && (
            <button className="key" onClick={clearFinished}>
              {t("queue.clearFinished")}
            </button>
          )}
        </div>
      )}
      {list.length === 0 ? (
        <div className="lcd mx-auto mt-14 max-w-md px-5 py-4 text-center text-sm">{t("queue.empty")}</div>
      ) : (
        <ul className="flex flex-col gap-2.5">
          {list.map((j) => (
            <JobRow key={j.id} job={j} live={live[j.id]} />
          ))}
        </ul>
      )}
    </div>
  );
}
