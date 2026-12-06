import { useEffect, useState, type FormEvent } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { videoDir } from "@tauri-apps/api/path";
import { api, PRESETS, type Preset } from "@/lib/api";
import { useJobs } from "@/stores/jobs";

const FOLDER_KEY = "idm.outputDir";
const PRESET_KEY = "idm.preset";

// Light per-machine conveniences only; M2 moves settings into SQLite.
const load = (k: string) => {
  try {
    return localStorage.getItem(k);
  } catch {
    return null;
  }
};
const save = (k: string, v: string) => {
  try {
    localStorage.setItem(k, v);
  } catch {
    /* storage unavailable: ignore */
  }
};

export function AddBar() {
  const add = useJobs((s) => s.add);
  const [url, setUrl] = useState("");
  const [folder, setFolder] = useState<string>(load(FOLDER_KEY) ?? "");
  const [preset, setPreset] = useState<Preset>((load(PRESET_KEY) as Preset) ?? "best_compat");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!folder) videoDir().then(setFolder).catch(() => {});
  }, [folder]);

  async function chooseFolder() {
    const picked = await open({ directory: true, defaultPath: folder || undefined });
    if (typeof picked === "string") {
      setFolder(picked);
      save(FOLDER_KEY, picked);
    }
  }

  async function submit(e: FormEvent) {
    e.preventDefault();
    setError(null);
    if (!url.trim()) return;
    setBusy(true);
    try {
      const id = await api.startDownload(url, folder, preset);
      add({ id, url: url.trim(), preset });
      setUrl("");
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  const field =
    "rounded-lg border border-neutral-300 bg-white px-3 py-2 text-sm outline-none focus:border-blue-500 focus:ring-2 focus:ring-blue-500/20 dark:border-neutral-700 dark:bg-neutral-900";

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
          value={preset}
          onChange={(e) => {
            setPreset(e.target.value as Preset);
            save(PRESET_KEY, e.target.value);
          }}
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
