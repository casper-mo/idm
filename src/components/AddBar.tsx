import { useCallback, useEffect, useState } from "react";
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
      setError(null);
      setBusy(true);
      try {
        setProbe({ url: link, result: await api.probeUrl(link, folder) });
      } catch (err) {
        setError(String(err));
      } finally {
        setBusy(false);
      }
    },
    [folder],
  );

  // The clipboard banner asks for an immediate fetch.
  useEffect(() => {
    if (fetchToken > 0) void fetchLink(useDraft.getState().url);
  }, [fetchToken, fetchLink]);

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

      {error && <p className={`${errorBox} whitespace-pre-line`}>{error}</p>}

      {probe && <Preview result={probe.result} onConfirm={confirm} onCancel={() => setProbe(null)} />}
    </div>
  );
}
