import { useTranslation } from "react-i18next";
import { useEngine } from "@/stores/engine";
import { useSettings } from "@/stores/settings";
import { secondaryBtn } from "@/components/ui";

export function EngineSettings() {
  const { t } = useTranslation();
  const { status, lastUpdate, update } = useEngine();
  const { settings, update: updateSettings } = useSettings();
  const checking = lastUpdate?.state === "checking";

  let message: string | null = null;
  if (lastUpdate) {
    const version = lastUpdate.version ?? "";
    message =
      lastUpdate.state === "checking"
        ? t("engine.checkingUpdate")
        : lastUpdate.state === "updated"
          ? t("engine.updated", { version })
          : lastUpdate.state === "up_to_date"
            ? t("engine.upToDate", { version })
            : t("engine.failed", { message: lastUpdate.message ?? "" });
  }

  return (
    <section className="space-y-3">
      <h3 className="font-semibold">{t("engine.title")}</h3>
      <div className="flex flex-wrap items-center gap-3 text-sm">
        <span dir="ltr" className="text-neutral-600 dark:text-neutral-400">
          yt-dlp {status?.ytdlpVersion ?? "?"} · ffmpeg {status?.ffmpegVersion ?? "?"}
        </span>
        <button
          className={secondaryBtn}
          disabled={checking}
          onClick={() => {
            useEngine.setState({ lastUpdate: { state: "checking", version: null, message: null } });
            void update();
          }}
        >
          {t("engine.updateNow")}
        </button>
        {message && (
          <span className={lastUpdate?.state === "failed" ? "text-red-600" : "text-neutral-500"}>{message}</span>
        )}
      </div>
      {status?.ytdlpPath && (
        <p className="truncate text-xs text-neutral-500" title={status.ytdlpPath}>
          {t("engine.location")}: <span dir="ltr">{status.ytdlpPath}</span>
        </p>
      )}
      {settings && (
        <label className="flex items-start gap-3 text-sm">
          <input
            type="checkbox"
            className="mt-0.5 size-4 accent-blue-600"
            checked={settings.autoUpdateEngine}
            onChange={(e) => updateSettings({ autoUpdateEngine: e.target.checked })}
          />
          <span>{t("engine.auto")}</span>
        </label>
      )}
    </section>
  );
}
