import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { api } from "@/lib/api";
import { applyLanguage } from "@/i18n";
import { useJobs } from "@/stores/jobs";
import { useSettings } from "@/stores/settings";
import { useEngine } from "@/stores/engine";
import { AppUpdateBanner } from "@/components/AppUpdateBanner";
import { EngineSettings } from "@/components/EngineSettings";
import { AddBar } from "@/components/AddBar";
import { ClipboardBanner } from "@/components/ClipboardBanner";
import { QueueTab } from "@/components/QueueTab";
import { HistoryTab } from "@/components/HistoryTab";
import { SettingsTab } from "@/components/SettingsTab";
import { cn } from "@/lib/utils";

type Tab = "queue" | "history" | "settings";

export default function App() {
  const { t } = useTranslation();
  const { load, upsert, remove, applyProgress, jobs } = useJobs();
  const { settings, load: loadSettings } = useSettings();
  const { status: engine, refresh: refreshEngine, setLastUpdate } = useEngine();
  const [tab, setTab] = useState<Tab>("queue");

  useEffect(() => {
    const subs = [
      api.onJob(upsert),
      api.onJobRemoved(remove),
      api.onProgress(applyProgress),
      api.onEngineUpdate(setLastUpdate),
    ];
    load();
    loadSettings();
    refreshEngine().catch(() => {});
    return () => {
      subs.forEach((p) => p.then((unlisten) => unlisten()));
    };
  }, [load, loadSettings, upsert, remove, applyProgress, refreshEngine, setLastUpdate]);

  useEffect(() => {
    if (settings) applyLanguage(settings.language);
  }, [settings?.language]); // eslint-disable-line react-hooks/exhaustive-deps

  const activeCount = Object.values(jobs).filter((j) => j.status !== "done").length;

  const tabs: { id: Tab; label: string; badge?: number }[] = [
    { id: "queue", label: t("app.queue"), badge: activeCount || undefined },
    { id: "history", label: t("app.history") },
    { id: "settings", label: t("app.settings") },
  ];

  return (
    <div className="flex h-screen flex-col">
      <header className="space-y-3 border-b border-neutral-200 bg-white px-6 pt-4 dark:border-neutral-800 dark:bg-neutral-900">
        <div className="flex items-center gap-2">
          <h1 className="text-lg font-semibold" dir="ltr">
            IDM
          </h1>
        </div>
        <AddBar />
        <AppUpdateBanner />
        <ClipboardBanner />
        <nav className="-mb-px flex gap-1" role="tablist">
          {tabs.map((x) => (
            <button
              key={x.id}
              role="tab"
              aria-selected={tab === x.id}
              onClick={() => setTab(x.id)}
              className={cn(
                "flex items-center gap-2 border-b-2 px-3 py-2 text-sm font-medium",
                tab === x.id
                  ? "border-blue-600 text-blue-600 dark:text-blue-400"
                  : "border-transparent text-neutral-500 hover:text-neutral-800 dark:hover:text-neutral-200",
              )}
            >
              {x.label}
              {x.badge != null && (
                <span className="rounded-full bg-blue-600 px-1.5 text-xs text-white tabular-nums">{x.badge}</span>
              )}
            </button>
          ))}
        </nav>
      </header>

      <main className="flex-1 overflow-y-auto px-6 py-4">
        {tab === "queue" && <QueueTab />}
        {tab === "history" && <HistoryTab />}
        {tab === "settings" && <SettingsTab engineSection={<EngineSettings />} />}
      </main>

      <footer
        className="border-t border-neutral-200 px-6 py-2 text-xs text-neutral-500 dark:border-neutral-800"
        dir="ltr"
      >
        {engine == null
          ? t("engine.checking")
          : engine.ytdlpVersion
            ? t("engine.versions", { ytdlp: engine.ytdlpVersion, ffmpeg: engine.ffmpegVersion ?? "missing" })
            : t("engine.missing", { dir: engine.binDir })}
      </footer>
    </div>
  );
}
