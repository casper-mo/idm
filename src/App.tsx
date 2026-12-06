import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { api } from "@/lib/api";
import { applyLanguage } from "@/i18n";
import { useJobs } from "@/stores/jobs";
import { useSettings } from "@/stores/settings";
import { useEngine } from "@/stores/engine";
import { AddBar } from "@/components/AddBar";
import { DeckCounters } from "@/components/DeckCounters";
import { ClipboardBanner } from "@/components/ClipboardBanner";
import { AppUpdateBanner } from "@/components/AppUpdateBanner";
import { QueueTab } from "@/components/QueueTab";
import { HistoryTab } from "@/components/HistoryTab";
import { SettingsTab } from "@/components/SettingsTab";
import { EngineSettings } from "@/components/EngineSettings";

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
  const tabs: { id: Tab; label: string }[] = [
    { id: "queue", label: activeCount ? `${t("app.queue")} · ${activeCount}` : t("app.queue") },
    { id: "history", label: t("app.history") },
    { id: "settings", label: t("app.settings") },
  ];

  return (
    <div className="flex h-full flex-col">
      <header className="plate mx-7 mt-5 space-y-3 px-5 py-4">
        <div className="flex items-center gap-4">
          <span className="font-label text-[22px] font-semibold tracking-[0.18em]" dir="ltr">
            IDM
          </span>
          <span className="engrave hidden sm:inline">{t("deck.subtitle")}</span>
          <DeckCounters />
        </div>
        <AddBar />
        <AppUpdateBanner />
        <ClipboardBanner />
      </header>

      <nav className="mx-7 mt-4 mb-2.5 flex items-center gap-1.5" role="tablist">
        {tabs.map((x) => (
          <button key={x.id} role="tab" aria-selected={tab === x.id} className="tab" onClick={() => setTab(x.id)}>
            {x.label}
          </button>
        ))}
      </nav>

      <main className="scroll-quiet flex-1 overflow-y-auto px-7 pb-4">
        {tab === "queue" && <QueueTab />}
        {tab === "history" && <HistoryTab />}
        {tab === "settings" && <SettingsTab engineSection={<EngineSettings />} />}
      </main>

      <footer className="engrave flex justify-between px-7 py-2 !normal-case !tracking-wider" dir="ltr">
        <span>
          {engine == null
            ? t("engine.checking")
            : engine.ytdlpVersion
              ? `yt-dlp ${engine.ytdlpVersion} · ffmpeg ${engine.ffmpegVersion ?? "—"}`
              : t("engine.missing", { dir: engine.binDir })}
        </span>
      </footer>
    </div>
  );
}
