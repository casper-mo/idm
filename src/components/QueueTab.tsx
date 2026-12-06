import { useTranslation } from "react-i18next";
import { api } from "@/lib/api";
import { sortedJobs, useJobs } from "@/stores/jobs";
import { JobRow } from "@/components/JobRow";
import { linkBtn } from "@/components/ui";

export function QueueTab() {
  const { t } = useTranslation();
  const { jobs, live, clearFinished } = useJobs();
  const list = sortedJobs(jobs);
  const anyPaused = list.some((j) => j.status === "paused");
  const anyRunning = list.some((j) => ["downloading", "merging", "queued"].includes(j.status));
  const anyFinished = list.some((j) => j.status === "done");

  return (
    <div>
      <div className="mb-3 flex items-center justify-end gap-4 text-xs">
        {anyRunning && (
          <button onClick={() => api.pauseAll()} className={linkBtn}>
            {t("queue.pauseAll")}
          </button>
        )}
        {anyPaused && (
          <button onClick={() => api.resumeAll()} className={linkBtn}>
            {t("queue.resumeAll")}
          </button>
        )}
        {anyFinished && (
          <button onClick={clearFinished} className="text-neutral-500 hover:underline">
            {t("queue.clearFinished")}
          </button>
        )}
      </div>
      {list.length === 0 ? (
        <p className="mt-16 text-center text-sm text-neutral-500">{t("queue.empty")}</p>
      ) : (
        <ul className="space-y-3">
          {list.map((j) => (
            <JobRow key={j.id} job={j} live={live[j.id]} />
          ))}
        </ul>
      )}
    </div>
  );
}
