import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import { videoDir } from "@tauri-apps/api/path";
import { api, PRESETS, type Preset, type ProbeResult } from "@/lib/api";
import { useSettings } from "@/stores/settings";
import { useDraft } from "@/stores/draft";
import { Preview } from "@/components/Preview";
import { errorBox, field, linkBtn, primaryBtn, secondaryBtn } from "@/components/ui";

export function AddBar() {
  const { t } = useTranslation();
  const { settings, update } = useSettings();
  const { url, setUrl, fetchToken } = useDraft();
  const [preset, setPreset] = useState<Preset | null>(null);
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
        className="flex gap-2"
      >
        <input
          className={`${field} flex-1`}
          placeholder={t("add.placeholder")}
          value={url}
          onChange={(e) => {
            setUrl(e.target.value);
            setProbe(null);
          }}
          autoFocus
          dir="ltr"
        />
        <button type="submit" disabled={busy || !url.trim() || !folder} className={`${primaryBtn} min-w-24`}>
          {busy ? t("add.reading") : t("add.fetch")}
        </button>
      </form>

      <div className="flex flex-wrap items-center gap-2 text-sm">
        <select
          className={field}
          value={activePreset}
          onChange={(e) => setPreset(e.target.value as Preset)}
          title={t("add.presetTitle")}
        >
          {PRESETS.map((p) => (
            <option key={p.value} value={p.value}>
              {t(`presets.${p.value}`)}
            </option>
          ))}
        </select>
        {activePreset !== defaultPreset && (
          <button type="button" className={`${linkBtn} text-xs`} onClick={() => update({ defaultPreset: activePreset })}>
            {t("add.makeDefault")}
          </button>
        )}
        <button type="button" onClick={chooseFolder} className={secondaryBtn}>
          {t("add.chooseFolder")}
        </button>
        <span className="min-w-0 flex-1 truncate text-neutral-500" title={folder} dir="ltr">
          {folder || t("add.noFolder")}
        </span>
      </div>

      {busy && (
        <p className="flex items-center gap-3 text-sm text-neutral-500">
          <span className="size-3 animate-spin rounded-full border-2 border-blue-600 border-t-transparent" />
          <span className="flex-1">{t("add.readingHint")}</span>
          <button type="button" className={linkBtn} onClick={cancelRead}>
            {t("preview.cancel")}
          </button>
        </p>
      )}

      {error && <p className={`${errorBox} whitespace-pre-line`}>{error}</p>}

      {probe && <Preview result={probe.result} onConfirm={confirm} onCancel={() => setProbe(null)} />}
    </div>
  );
}
