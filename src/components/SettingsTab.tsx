import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import { PRESETS, SUBTITLE_LANGS } from "@/lib/api";
import { LANGUAGES } from "@/i18n";
import { useSettings } from "@/stores/settings";
import { AccountsSettings } from "@/components/AccountsSettings";
import { LedSwitch, Panel } from "@/components/deck/Panel";
import { cn } from "@/lib/utils";

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center gap-3 py-1.5 text-sm">
      <span className="w-52 shrink-0">{label}</span>
      <div className="flex min-w-0 flex-1 flex-wrap items-center gap-1.5">{children}</div>
    </div>
  );
}

/** A row of latched keys, one per option. */
function Selector<T extends string | number>({
  value,
  options,
  onChange,
  label,
}: {
  value: T;
  options: { value: T; label: string; ltr?: boolean }[];
  onChange: (v: T) => void;
  label: string;
}) {
  return (
    <div className="flex flex-wrap gap-1" role="radiogroup" aria-label={label}>
      {options.map((o) => (
        <button
          key={String(o.value)}
          role="radio"
          aria-checked={value === o.value}
          className={cn("key min-h-7 px-2.5", value === o.value && "key-on")}
          onClick={() => onChange(o.value)}
        >
          <span dir={o.ltr ? "ltr" : undefined}>{o.label}</span>
        </button>
      ))}
    </div>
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
    <div className="mx-auto max-w-4xl space-y-3">
      <Panel title={t("settings.general")}>
        <Row label={t("settings.language")}>
          <Selector
            label={t("settings.language")}
            value={settings.language}
            options={LANGUAGES.map((l) => ({ value: l.code, label: l.name }))}
            onChange={(language) => update({ language })}
          />
        </Row>
        <Row label={t("settings.folder")}>
          <span className="lcd min-w-0 flex-1 truncate px-3 py-1.5 text-[13px]" dir="ltr" title={settings.outputDir ?? ""}>
            {settings.outputDir}
          </span>
          <button className="key" onClick={chooseFolder}>
            {t("add.change")}
          </button>
        </Row>
        <Row label={t("settings.defaultPreset")}>
          <Selector
            label={t("settings.defaultPreset")}
            value={settings.defaultPreset}
            options={PRESETS.map((p) => ({ value: p.value, label: t(`presets.${p.value}`) }))}
            onChange={(defaultPreset) => update({ defaultPreset })}
          />
        </Row>
        <Row label={t("settings.concurrency")}>
          <Selector
            label={t("settings.concurrency")}
            value={settings.maxConcurrent}
            options={[1, 2, 3, 4, 5].map((n) => ({ value: n, label: String(n), ltr: true }))}
            onChange={(maxConcurrent) => update({ maxConcurrent })}
          />
        </Row>
      </Panel>

      <Panel title={t("settings.behavior")}>
        <LedSwitch k="notifications" label={t("settings.notifications")} />
        <LedSwitch k="clipboardWatch" label={t("settings.clipboard")} />
        <LedSwitch k="minimizeToTray" label={t("settings.tray")} hint={t("settings.trayHint")} />
      </Panel>

      <Panel title={t("subs.title")}>
        <LedSwitch k="subtitles" label={t("subs.enable")} hint={t("subs.enableHint")} />
        <Row label={t("subs.languages")}>
          <div className="flex flex-wrap gap-1" role="group" aria-label={t("subs.languages")}>
            {SUBTITLE_LANGS.map((code) => {
              const on = settings.subtitleLangs.includes(code);
              return (
                <button
                  key={code}
                  role="checkbox"
                  aria-checked={on}
                  title={t(`langs.${code}`)}
                  className={cn("key min-h-7 px-2.5", on && "key-on")}
                  onClick={() =>
                    update({
                      subtitleLangs: on ? settings.subtitleLangs.filter((c) => c !== code) : [...settings.subtitleLangs, code],
                    })
                  }
                >
                  <span dir="ltr">{code.toUpperCase()}</span>
                </button>
              );
            })}
          </div>
        </Row>
        <p className="text-xs text-[var(--engrave)]">{t("subs.rule")}</p>
        <LedSwitch k="embedSubtitles" label={t("subs.embed")} hint={t("subs.embedHint")} />
      </Panel>

      <AccountsSettings />

      {engineSection}
    </div>
  );
}
