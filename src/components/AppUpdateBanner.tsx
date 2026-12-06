import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

/**
 * Checks GitHub Releases for a newer IDM once per launch (installed builds
 * only) and offers to install it. Needs the updater public key in
 * tauri.conf.json; until then the check just fails quietly.
 */
export function AppUpdateBanner() {
  const { t } = useTranslation();
  const [update, setUpdate] = useState<Update | null>(null);
  const [installing, setInstalling] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!import.meta.env.PROD) return;
    check()
      .then((u) => setUpdate(u))
      .catch(() => {});
  }, []);

  if (!update) return null;

  return (
    <div className="lcd flex items-center gap-3 px-3 py-2 text-[13px] text-[var(--ok)] [text-shadow:none]">
      <span className="lamp lamp-ok" aria-hidden />
      <span className="flex-1">{t("appUpdate.available", { version: update.version })}</span>
      {error && <span className="text-[var(--fault)]">{error}</span>}
      <button
        className="key key-go"
        disabled={installing}
        onClick={async () => {
          setInstalling(true);
          try {
            await update.downloadAndInstall();
            await relaunch();
          } catch (e) {
            setError(String(e));
            setInstalling(false);
          }
        }}
      >
        {installing ? t("appUpdate.installing") : t("appUpdate.install")}
      </button>
      {!installing && (
        <button className="key" onClick={() => setUpdate(null)}>
          {t("appUpdate.later")}
        </button>
      )}
    </div>
  );
}
