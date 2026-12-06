import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { readText } from "@tauri-apps/plugin-clipboard-manager";
import { useDraft } from "@/stores/draft";
import { useSettings } from "@/stores/settings";

const SUPPORTED =
  /^https?:\/\/([a-z0-9-]+\.)*(youtube\.com|youtu\.be|facebook\.com|fb\.watch|instagram\.com|tiktok\.com)\/\S+$/i;

/** When the window gets focus with a supported link on the clipboard, offer it. Never starts anything by itself. */
export function ClipboardBanner() {
  const { t } = useTranslation();
  const enabled = useSettings((s) => s.settings?.clipboardWatch ?? false);
  const { url: draft, useAndFetch } = useDraft();
  const [offer, setOffer] = useState<string | null>(null);
  const seen = useRef<string | null>(null);

  useEffect(() => {
    if (!enabled) return;
    const check = async () => {
      try {
        const text = (await readText())?.trim();
        if (text && SUPPORTED.test(text) && text !== seen.current) setOffer(text);
      } catch {
        /* empty or non-text clipboard */
      }
    };
    void check();
    const unlisten = getCurrentWindow().onFocusChanged(({ payload: focused }) => {
      if (focused) void check();
    });
    return () => {
      void unlisten.then((f) => f());
    };
  }, [enabled]);

  if (!enabled || !offer || offer === draft) return null;

  const close = () => {
    seen.current = offer;
    setOffer(null);
  };

  return (
    <div className="flex items-center gap-3 rounded-lg bg-blue-50 px-3 py-2 text-sm dark:bg-blue-950">
      <span className="shrink-0 font-medium">{t("clipboard.found")}</span>
      <span className="min-w-0 flex-1 truncate text-neutral-500" dir="ltr">
        {offer}
      </span>
      <button
        className="shrink-0 font-medium text-blue-600 hover:underline"
        onClick={() => {
          useAndFetch(offer);
          close();
        }}
      >
        {t("clipboard.use")}
      </button>
      <button className="shrink-0 text-neutral-500 hover:underline" onClick={close}>
        {t("clipboard.dismiss")}
      </button>
    </div>
  );
}
