import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { ask } from "@tauri-apps/plugin-dialog";
import { api, type Job } from "@/lib/api";
import { JobRow } from "@/components/JobRow";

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
      <div className="mb-2.5 flex items-center gap-3">
        <label className="lcd flex w-72 items-center px-3 py-2">
          <span className="sr-only">{t("history.search")}</span>
          <input
            className="lcd-input text-[14px]"
            placeholder={t("history.search")}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        </label>
        <span className="flex-1" />
        {jobs.length > 0 && (
          <button
            className="key"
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
        <div className="lcd mx-auto mt-14 max-w-md px-5 py-4 text-center text-sm">{t("history.empty")}</div>
      ) : (
        <ul className="flex flex-col gap-2.5">
          {shown.map((j) => (
            <JobRow key={j.id} job={j} />
          ))}
        </ul>
      )}
    </div>
  );
}
