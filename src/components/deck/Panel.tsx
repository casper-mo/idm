import type { ReactNode } from "react";
import type { Settings } from "@/lib/api";
import { useSettings } from "@/stores/settings";

/** A raised faceplate section with an engraved title. */
export function Panel({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="plate px-5 py-4">
      <h3 className="engrave mb-3 text-[11px]">{title}</h3>
      <div className="space-y-1">{children}</div>
    </section>
  );
}

/** On/off switch drawn as an LED key. */
export function LedSwitch({ k, label, hint }: { k: keyof Settings; label: string; hint?: string }) {
  const { settings, update } = useSettings();
  if (!settings) return null;
  const on = Boolean(settings[k]);
  return (
    <label className="flex cursor-pointer items-start gap-3 py-1.5 text-sm">
      <input
        type="checkbox"
        className="led-check mt-0.5"
        checked={on}
        onChange={(e) => update({ [k]: e.target.checked } as Partial<Settings>)}
      />
      <span>
        {label}
        {hint && <span className="block text-xs text-[var(--engrave)]">{hint}</span>}
      </span>
    </label>
  );
}

