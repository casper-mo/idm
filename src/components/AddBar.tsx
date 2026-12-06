import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import { videoDir } from "@tauri-apps/api/path";
import { api, PRESET_SHORT, PRESETS, type Preset, type ProbeResult } from "@/lib/api";
import { useSettings } from "@/stores/settings";
import { useDraft } from "@/stores/draft";
import { Preview } from "@/components/Preview";
import { Meter } from "@/components/deck/Meter";
import { PlayIcon } from "@/components/deck/Icons";
import { cn } from "@/lib/utils";

export function AddBar() {
  const { t } = useTranslation();
  const { settings, update } = useSettings();
  const { url, setUrl, fetchToken } = useDraft();
  const [preset, setPreset] = useState<Preset | null>(null);
  const [cc, setCc] = useState<boolean | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [probe, setProbe] = useState<{ url: string; result: ProbeResult } | null>(null);
  // Each read gets an id; a result that arrives after Cancel (or after a newer
  // read started) is ignored.
  const requestId = useRef(0);
  const handledToken = useRef(0);

  const folder = settings?.outputDir ?? "";
  const defaultPreset = settings?.defaultPreset ?? "best_compat";
  const activePreset = preset ?? defaultPreset;
  const audioOnly = activePreset === "audio_mp3";
  const wantSubs = !audioOnly && (cc ?? settings?.subtitles ?? true);

  // First run: default to the Windows Videos folder.
  useEffect(() => {
    if (settings && !settings.outputDir) {
      videoDir()
        .then((dir) => update({ outputDir: dir }))
        .catch(() => {});
    }
  }, [settings, update]);

  const fetchLink = useCallback(
    async (link: string) => {
      link = link.trim();
      if (!link || !folder) return;
      const myId = ++requestId.current;
      setError(null);
      setProbe(null);
      setBusy(true);
      try {
        const result = await api.probeUrl(link, folder);
        if (myId === requestId.current) setProbe({ url: link, result });
      } catch (err) {
        if (myId === requestId.current) setError(String(err));
      } finally {
        if (myId === requestId.current) setBusy(false);
      }
    },
    [folder],
  );

  // The clipboard banner asks for an immediate fetch. Handle each request
  // once (fetchLink changes identity when the folder changes).
  useEffect(() => {
    if (fetchToken > handledToken.current) {
      handledToken.current = fetchToken;
      void fetchLink(useDraft.getState().url);
    }
  }, [fetchToken, fetchLink]);

  function cancelRead() {
    requestId.current++;
    setBusy(false);
  }

  async function chooseFolder() {
    const picked = await open({ directory: true, defaultPath: folder || undefined });
    if (typeof picked === "string") await update({ outputDir: picked });
  }

  async function confirm(selected: number[]) {
    if (!probe) return;
    const { result } = probe;
    setError(null);
    try {
      await api.addBatch({
        sourceUrl: probe.url,
        outputDir: folder,
        preset: activePreset,
        kind: result.kind,
        title: result.title,
        playlistCount: result.kind === "playlist" ? result.entries.length : null,
        subtitles: wantSubs,
        entries: selected.map((i) => {
          const e = result.entries[i];
          return {
            url: e.url,
            videoId: e.videoId,
            title: e.title,
            playlistIndex: e.playlistIndex,
            durationS: e.durationS,
            thumbnailUrl: e.thumbnailUrl,
          };
        }),
      });
      setProbe(null);
      setUrl("");
    } catch (err) {
      setError(String(err));
    }
  }

  return (
    <div className="space-y-3">
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void fetchLink(url);
        }}
        className="flex gap-3"
      >
        <label className="lcd flex flex-1 items-center px-4 py-3.5" dir="ltr">
          <span className="sr-only">{t("add.link")}</span>
          <input
            className="lcd-input"
            placeholder={t("add.placeholder")}
            value={url}
            onChange={(e) => {
              setUrl(e.target.value);
              setProbe(null);
            }}
            autoFocus
            spellCheck={false}
          />
        </label>
        <button type="submit" disabled={busy || !url.trim() || !folder} className="key key-go min-w-28 px-5 text-[13px]">
          <PlayIcon />
          {busy ? t("add.reading") : t("add.fetch")}
        </button>
      </form>

      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        <div className="flex flex-wrap items-center gap-1" role="radiogroup" aria-label={t("add.quality")}>
          <span className="engrave me-2">{t("add.quality")}</span>
          {PRESETS.map((p) => (
            <button
              key={p.value}
              role="radio"
              aria-checked={activePreset === p.value}
              title={t(`presets.${p.value}`)}
              className={cn("key min-h-7 px-2.5 normal-case", activePreset === p.value && "key-on")}
              onClick={() => setPreset(p.value)}
            >
              <span dir="ltr">{PRESET_SHORT[p.value]}</span>
            </button>
          ))}
          <button
            role="switch"
            aria-checked={wantSubs}
            disabled={audioOnly}
            title={audioOnly ? t("subs.audioNone") : t("subs.ccTitle", { langs: (settings?.subtitleLangs ?? []).join(", ").toUpperCase() })}
            className={cn("key ms-2 min-h-7 px-2.5", wantSubs && "key-on")}
            onClick={() => setCc(!wantSubs)}
          >
            CC
          </button>
          {activePreset !== defaultPreset && (
            <button className="engrave ms-2 underline underline-offset-4" onClick={() => update({ defaultPreset: activePreset })}>
              {t("add.makeDefault")}
            </button>
          )}
        </div>
        <div className="ms-auto flex min-w-0 items-center gap-3">
          <span className="engrave">{t("add.saveTo")}</span>
          <span className="min-w-0 truncate font-read text-[13px]" dir="ltr" title={folder}>
            {folder || t("add.noFolder")}
          </span>
          <button className="key" onClick={chooseFolder}>
            {t("add.change")}
          </button>
        </div>
      </div>

      {busy && (
        <div className="lcd flex items-center gap-4 px-3 py-2 text-[13px]">
          <Meter fraction={null} className="w-40" />
          <span className="flex-1">{t("add.readingHint")}</span>
          <button className="key" onClick={cancelRead}>
            {t("preview.cancel")}
          </button>
        </div>
      )}

      {error && (
        <p className="lcd whitespace-pre-line px-3 py-2 text-[13px]" style={{ color: "var(--fault)", textShadow: "none" }} role="alert">
          {error}
        </p>
      )}

      {probe && <Preview result={probe.result} onConfirm={confirm} onCancel={() => setProbe(null)} />}
    </div>
  );
}
