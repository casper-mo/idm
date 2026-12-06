import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, type CookieInfo, type Platform } from "@/lib/api";
import { useSettings } from "@/stores/settings";

const PLATFORMS: { id: Platform; name: string }[] = [
  { id: "instagram", name: "Instagram" },
  { id: "facebook", name: "Facebook" },
  { id: "tiktok", name: "TikTok" },
  { id: "youtube", name: "YouTube" },
];

/** Cookie import per site, for links that need a login (mostly Instagram/Facebook). */
export function AccountsSettings() {
  const { settings, update } = useSettings();
  const [cookies, setCookies] = useState<CookieInfo[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api.listCookies().then(setCookies).catch((e) => setError(String(e)));
  }, []);

  async function importFor(platform: Platform) {
    setError(null);
    const file = await open({
      multiple: false,
      directory: false,
      filters: [{ name: "cookies.txt", extensions: ["txt"] }],
    });
    if (typeof file !== "string") return;
    try {
      setCookies(await api.importCookies(platform, file));
    } catch (e) {
      setError(String(e));
    }
  }

  async function removeFor(platform: Platform) {
    setError(null);
    try {
      setCookies(await api.removeCookies(platform));
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <section className="space-y-4">
      <div>
        <h3 className="font-semibold">Accounts</h3>
        <p className="mt-1 text-sm text-neutral-500">
          Some Instagram and Facebook videos only download when you're logged in. Export a{" "}
          <span className="font-medium">cookies.txt</span> file from your browser (for example with the "Get
          cookies.txt LOCALLY" extension) and import it here. It stays on this PC. Using a secondary account is
          safer.
        </p>
      </div>

      <ul className="divide-y divide-neutral-200 rounded-xl border border-neutral-200 dark:divide-neutral-800 dark:border-neutral-800">
        {PLATFORMS.map((p) => {
          const c = cookies.find((x) => x.platform === p.id);
          return (
            <li key={p.id} className="flex items-center gap-3 px-4 py-3 text-sm">
              <span className="w-24 font-medium">{p.name}</span>
              <span className="flex-1 text-neutral-500">
                {c ? `Cookies imported ${new Date(c.importedAt).toLocaleDateString()}` : "Not logged in"}
              </span>
              <button className="text-blue-600 hover:underline" onClick={() => importFor(p.id)}>
                {c ? "Replace…" : "Import cookies…"}
              </button>
              {c && (
                <button className="text-neutral-500 hover:underline" onClick={() => removeFor(p.id)}>
                  Remove
                </button>
              )}
            </li>
          );
        })}
      </ul>

      {settings && (
        <label className="flex items-start gap-3 text-sm">
          <input
            type="checkbox"
            className="mt-0.5 size-4 accent-blue-600"
            checked={settings.firefoxCookies}
            onChange={(e) => update({ firefoxCookies: e.target.checked })}
          />
          <span>
            Use my Firefox login for Facebook, Instagram and TikTok
            <span className="block text-xs text-neutral-500">
              Reads cookies from Firefox when no file is imported. Chrome and Edge block this on Windows.
            </span>
          </span>
        </label>
      )}

      {error && (
        <p className="rounded-lg bg-red-50 px-3 py-2 text-sm text-red-700 dark:bg-red-950 dark:text-red-300">
          {error}
        </p>
      )}
    </section>
  );
}
