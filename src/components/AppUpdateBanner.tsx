import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { linkBtn } from "@/components/ui";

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
    <div className="flex items-center gap-3 rounded-lg bg-green-50 px-3 py-2 text-sm dark:bg-green-950">
      <span className="flex-1">{t("appUpdate.available", { version: update.version })}</span>
      {error && <span className="text-red-600">{error}</span>}
      <button
        className={`${linkBtn} font-medium`}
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
        <button className="text-neutral-500 hover:underline" onClick={() => setUpdate(null)}>
          {t("appUpdate.later")}
        </button>
      )}
    </div>
  );
}
