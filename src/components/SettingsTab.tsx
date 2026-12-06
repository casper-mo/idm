import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import { PRESETS, type Preset, type Settings } from "@/lib/api";
import { LANGUAGES } from "@/i18n";
import { useSettings } from "@/stores/settings";
import { AccountsSettings } from "@/components/AccountsSettings";
import { field, secondaryBtn } from "@/components/ui";

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center gap-3 py-2 text-sm">
      <span className="w-48 shrink-0 text-neutral-600 dark:text-neutral-400">{label}</span>
      <div className="flex min-w-0 flex-1 items-center gap-2">{children}</div>
    </div>
  );
}

function Toggle({ k, label, hint }: { k: keyof Settings; label: string; hint?: string }) {
  const { settings, update } = useSettings();
  if (!settings) return null;
  return (
    <label className="flex items-start gap-3 py-2 text-sm">
      <input
        type="checkbox"
        className="mt-0.5 size-4 accent-blue-600"
        checked={Boolean(settings[k])}
        onChange={(e) => update({ [k]: e.target.checked } as Partial<Settings>)}
      />
      <span>
        {label}
        {hint && <span className="block text-xs text-neutral-500">{hint}</span>}
      </span>
    </label>
  );
}

export function SettingsTab({ engineSection }: { engineSection?: ReactNode }) {
  const { t } = useTranslation();
  const { settings, update } = useSettings();
  if (!settings) return null;

  async function chooseFolder() {
    const picked = await open({ directory: true, defaultPath: settings?.outputDir ?? undefined });
    if (typeof picked === "string") await update({ outputDir: picked });
  }

  return (
    <div className="max-w-3xl space-y-8">
      <section>
        <h3 className="mb-2 font-semibold">{t("settings.general")}</h3>
        <Row label={t("settings.language")}>
          <select className={field} value={settings.language} onChange={(e) => update({ language: e.target.value })}>
            {LANGUAGES.map((l) => (
              <option key={l.code} value={l.code}>
                {l.name}
              </option>
            ))}
          </select>
        </Row>
        <Row label={t("settings.folder")}>
          <span className="min-w-0 flex-1 truncate" dir="ltr" title={settings.outputDir ?? ""}>
            {settings.outputDir}
          </span>
          <button className={secondaryBtn} onClick={chooseFolder}>
            {t("add.chooseFolder")}
          </button>
        </Row>
        <Row label={t("settings.defaultPreset")}>
          <select
            className={field}
            value={settings.defaultPreset}
            onChange={(e) => update({ defaultPreset: e.target.value as Preset })}
          >
            {PRESETS.map((p) => (
              <option key={p.value} value={p.value}>
                {t(`presets.${p.value}`)}
              </option>
            ))}
          </select>
        </Row>
        <Row label={t("settings.concurrency")}>
          <select
            className={field}
            value={settings.maxConcurrent}
            onChange={(e) => update({ maxConcurrent: Number(e.target.value) })}
          >
            {[1, 2, 3, 4, 5].map((n) => (
              <option key={n}>{n}</option>
            ))}
          </select>
        </Row>
      </section>

      <section>
        <h3 className="mb-2 font-semibold">{t("settings.behavior")}</h3>
        <Toggle k="notifications" label={t("settings.notifications")} />
        <Toggle k="clipboardWatch" label={t("settings.clipboard")} />
        <Toggle k="minimizeToTray" label={t("settings.tray")} hint={t("settings.trayHint")} />
      </section>

      <AccountsSettings />

      {engineSection}
    </div>
  );
}
