import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import { api, type CookieInfo, type Platform } from "@/lib/api";
import { useSettings } from "@/stores/settings";
import { errorBox, linkBtn } from "@/components/ui";

const PLATFORMS: { id: Platform; name: string }[] = [
  { id: "instagram", name: "Instagram" },
  { id: "facebook", name: "Facebook" },
  { id: "tiktok", name: "TikTok" },
  { id: "youtube", name: "YouTube" },
];

/** Cookie import per site, for links that need a login (mostly Instagram/Facebook). */
export function AccountsSettings() {
  const { t, i18n } = useTranslation();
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
        <h3 className="font-semibold">{t("accounts.title")}</h3>
        <p className="mt-1 text-sm text-neutral-500">{t("accounts.intro")}</p>
      </div>

      <ul className="divide-y divide-neutral-200 rounded-xl border border-neutral-200 dark:divide-neutral-800 dark:border-neutral-800">
        {PLATFORMS.map((p) => {
          const c = cookies.find((x) => x.platform === p.id);
          return (
            <li key={p.id} className="flex items-center gap-3 px-4 py-3 text-sm">
              <span className="w-24 font-medium">{p.name}</span>
              <span className="flex-1 text-neutral-500">
                {c
                  ? t("accounts.imported", { date: new Date(c.importedAt).toLocaleDateString(i18n.language) })
                  : t("accounts.notLoggedIn")}
              </span>
              <button className={linkBtn} onClick={() => importFor(p.id)}>
                {c ? t("accounts.replace") : t("accounts.import")}
              </button>
              {c && (
                <button className="text-neutral-500 hover:underline" onClick={() => removeFor(p.id)}>
                  {t("accounts.remove")}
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
            {t("accounts.firefox")}
            <span className="block text-xs text-neutral-500">{t("accounts.firefoxHint")}</span>
          </span>
        </label>
      )}

      {error && <p className={errorBox}>{error}</p>}
    </section>
  );
}
