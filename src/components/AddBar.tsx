import { useEffect, useState, type FormEvent } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { videoDir } from "@tauri-apps/api/path";
import { api, PRESETS, type Preset } from "@/lib/api";
import { useSettings } from "@/stores/settings";

export const field =
  "rounded-lg border border-neutral-300 bg-white px-3 py-2 text-sm outline-none focus:border-blue-500 focus:ring-2 focus:ring-blue-500/20 dark:border-neutral-700 dark:bg-neutral-900";

export function AddBar() {
  const { settings, update } = useSettings();
  const [url, setUrl] = useState("");
  const [preset, setPreset] = useState<Preset | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const folder = settings?.outputDir ?? "";
  const activePreset = preset ?? settings?.defaultPreset ?? "best_compat";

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

  async function submit(e: FormEvent) {
    e.preventDefault();
    setError(null);
    const link = url.trim();
    if (!link) return;
    setBusy(true);
    try {
      await api.addBatch({ sourceUrl: link, outputDir: folder, preset: activePreset, entries: [{ url: link }] });
      setUrl("");
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <form onSubmit={submit} className="space-y-3">
      <div className="flex gap-2">
        <input
          className={`${field} flex-1`}
          placeholder="Paste a YouTube, Facebook, Instagram or TikTok link"
          value={url}
          onChange={(e) => setUrl(e.target.value)}
          autoFocus
          dir="ltr"
        />
        <button
          type="submit"
          disabled={busy || !url.trim() || !folder}
          className="rounded-lg bg-blue-600 px-4 py-2 text-sm font-semibold text-white hover:bg-blue-700 disabled:cursor-not-allowed disabled:opacity-50"
        >
          Download
        </button>
      </div>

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
    </form>
  );
}
