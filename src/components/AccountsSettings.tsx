import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import { api, type CookieInfo, type Platform } from "@/lib/api";
import { LedSwitch, Panel } from "@/components/deck/Panel";
import { cn } from "@/lib/utils";

const PLATFORMS: Platform[] = ["instagram", "facebook", "tiktok", "youtube"];

/** Cookie import per site, for links that need a login (mostly Instagram/Facebook). */
export function AccountsSettings() {
  const { t, i18n } = useTranslation();
  const [cookies, setCookies] = useState<CookieInfo[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api.listCookies().then(setCookies).catch((e) => setError(String(e)));
  }, []);

  async function importFor(platform: Platform) {
    setError(null);
    const file = await open({ multiple: false, directory: false, filters: [{ name: "cookies.txt", extensions: ["txt"] }] });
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
    <Panel title={t("accounts.title")}>
      <p className="mb-2 text-sm text-[var(--engrave)]">{t("accounts.intro")}</p>
      <ul className="space-y-1.5">
        {PLATFORMS.map((p) => {
          const c = cookies.find((x) => x.platform === p);
          return (
            <li key={p} className="flex items-center gap-3 text-sm">
              <span className={cn("lamp", c && "lamp-ok")} aria-hidden />
              <span className="w-28 font-semibold">{t(`platforms.${p}`)}</span>
              <span className="flex-1 text-[var(--engrave)]">
                {c
                  ? t("accounts.imported", { date: new Date(c.importedAt).toLocaleDateString(i18n.language) })
                  : t("accounts.notLoggedIn")}
              </span>
              <button className="key" onClick={() => importFor(p)}>
                {c ? t("accounts.replace") : t("accounts.import")}
              </button>
              {c && (
                <button className="key" onClick={() => removeFor(p)}>
                  {t("accounts.remove")}
                </button>
              )}
            </li>
          );
        })}
      </ul>
      <div className="pt-2">
        <LedSwitch k="firefoxCookies" label={t("accounts.firefox")} hint={t("accounts.firefoxHint")} />
      </div>
      {error && (
        <p className="lcd mt-2 px-3 py-2 text-[13px] text-[var(--fault)] [text-shadow:none]" role="alert">
          {error}
        </p>
      )}
    </Panel>
  );
}
