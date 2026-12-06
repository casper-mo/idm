import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { ask } from "@tauri-apps/plugin-dialog";
import { api, type Job } from "@/lib/api";
import { JobRow } from "@/components/JobRow";
import { field, linkBtn } from "@/components/ui";

/** Finished downloads (status done), newest first, straight from SQLite. */
export function HistoryTab() {
  const { t } = useTranslation();
  const [jobs, setJobs] = useState<Job[]>([]);
  const [query, setQuery] = useState("");

  const reload = useCallback(() => {
    api.listJobs(true).then(setJobs).catch(() => {});
  }, []);

  useEffect(() => {
    reload();
    const subs = [
      api.onJob((j) => {
        if (j.status === "done") reload();
      }),
      api.onJobRemoved(() => reload()),
    ];
    return () => {
      subs.forEach((p) => p.then((f) => f()));
    };
  }, [reload]);

  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return jobs;
    return jobs.filter((j) => `${j.title ?? ""} ${j.batchTitle ?? ""} ${j.url}`.toLowerCase().includes(q));
  }, [jobs, query]);

  return (
    <div>
      <div className="mb-3 flex items-center gap-3">
        <input
          className={`${field} max-w-xs flex-1 py-1`}
          placeholder={t("history.search")}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
        <span className="flex-1" />
        {jobs.length > 0 && (
          <button
            className={`${linkBtn} text-xs`}
            onClick={async () => {
              if (await ask(t("history.confirmClear"), { title: "IDM", kind: "warning" })) {
                await api.clearHistory();
                reload();
              }
            }}
          >
            {t("history.clear")}
          </button>
        )}
      </div>
      {shown.length === 0 ? (
        <p className="mt-16 text-center text-sm text-neutral-500">{t("history.empty")}</p>
      ) : (
        <ul className="space-y-3">
          {shown.map((j) => (
            <JobRow key={j.id} job={j} />
          ))}
        </ul>
      )}
    </div>
  );
}
