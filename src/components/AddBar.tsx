import { useEffect, useState, type FormEvent } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { videoDir } from "@tauri-apps/api/path";
import { api, PRESETS, type Preset, type ProbeResult } from "@/lib/api";
import { useSettings } from "@/stores/settings";
import { Preview } from "@/components/Preview";

export const field =
  "rounded-lg border border-neutral-300 bg-white px-3 py-2 text-sm outline-none focus:border-blue-500 focus:ring-2 focus:ring-blue-500/20 dark:border-neutral-700 dark:bg-neutral-900";

export function AddBar() {
  const { settings, update } = useSettings();
  const [url, setUrl] = useState("");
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

  async function chooseFolder() {
    const picked = await open({ directory: true, defaultPath: folder || undefined });
    if (typeof picked === "string") await update({ outputDir: picked });
  }

  async function fetchLink(e: FormEvent) {
    e.preventDefault();
    const link = url.trim();
    if (!link || busy) return;
    setError(null);
    setBusy(true);
    try {
      setProbe({ url: link, result: await api.probeUrl(link, folder) });
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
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
      <form onSubmit={fetchLink} className="flex gap-2">
        <input
          className={`${field} flex-1`}
          placeholder="Paste a YouTube video or playlist, Facebook, Instagram or TikTok link"
          value={url}
          onChange={(e) => {
            setUrl(e.target.value);
            setProbe(null);
          }}
          autoFocus
          dir="ltr"
        />
        <button
          type="submit"
          disabled={busy || !url.trim() || !folder}
          className="min-w-24 rounded-lg bg-blue-600 px-4 py-2 text-sm font-semibold text-white hover:bg-blue-700 disabled:cursor-not-allowed disabled:opacity-50"
        >
          {busy ? "Reading…" : "Fetch"}
        </button>
      </form>

      <div className="flex flex-wrap items-center gap-2 text-sm">
        <select
          className={field}
          value={activePreset}
          onChange={(e) => setPreset(e.target.value as Preset)}
          title="Quality for this download"
        >
          {PRESETS.map((p) => (
            <option key={p.value} value={p.value}>
              {p.label}
            </option>
          ))}
        </select>
        {activePreset !== defaultPreset && (
          <button
            type="button"
            className="text-xs text-blue-600 hover:underline"
            onClick={() => update({ defaultPreset: activePreset })}
          >
            Make default
          </button>
        )}
        <button
          type="button"
          onClick={chooseFolder}
          className="rounded-lg border border-neutral-300 px-3 py-2 hover:bg-neutral-100 dark:border-neutral-700 dark:hover:bg-neutral-800"
        >
          Choose folder…
        </button>
        <span className="min-w-0 flex-1 truncate text-neutral-500" title={folder} dir="ltr">
          {folder || "No folder selected"}
        </span>
      </div>

      {error && (
        <p className="rounded-lg bg-red-50 px-3 py-2 text-sm text-red-700 dark:bg-red-950 dark:text-red-300">
          {error}
        </p>
      )}

      {probe && <Preview result={probe.result} onConfirm={confirm} onCancel={() => setProbe(null)} />}
    </div>
  );
}
