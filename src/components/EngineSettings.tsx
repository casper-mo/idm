import { useTranslation } from "react-i18next";
import { useEngine } from "@/stores/engine";
import { LedSwitch, Panel } from "@/components/deck/Panel";

export function EngineSettings() {
  const { t } = useTranslation();
  const { status, lastUpdate, update } = useEngine();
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
    <Panel title={t("engine.title")}>
      <div className="flex flex-wrap items-center gap-3">
        <div className="lcd flex gap-6 px-3 py-1.5 text-[13px]" dir="ltr">
          <span>
            <span className="lcd-caption">yt-dlp</span>
            {status?.ytdlpVersion ?? "—"}
          </span>
          <span>
            <span className="lcd-caption">ffmpeg</span>
            {status?.ffmpegVersion ?? "—"}
          </span>
        </div>
        <button
          className="key"
          disabled={checking}
          onClick={() => {
            useEngine.setState({ lastUpdate: { state: "checking", version: null, message: null } });
            void update();
          }}
        >
          {t("engine.updateNow")}
        </button>
        {message && (
          <span className={lastUpdate?.state === "failed" ? "text-sm text-[var(--rec)]" : "text-sm text-[var(--engrave)]"}>
            {message}
          </span>
        )}
      </div>
      {status?.ytdlpPath && (
        <p className="truncate pt-1 text-xs text-[var(--engrave)]" title={status.ytdlpPath}>
          {t("engine.location")}: <span dir="ltr">{status.ytdlpPath}</span>
        </p>
      )}
      <LedSwitch k="autoUpdateEngine" label={t("engine.auto")} />
    </Panel>
  );
}
