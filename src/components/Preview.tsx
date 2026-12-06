import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import type { ProbeResult } from "@/lib/api";
import { formatDuration, textDir } from "@/lib/utils";

interface Props {
  result: ProbeResult;
  onConfirm: (selectedIndexes: number[]) => Promise<void>;
  onCancel: () => void;
}

/** Checklist shown after a link is read. Already-downloaded items start unticked. */
export function Preview({ result, onConfirm, onCancel }: Props) {
  const { t } = useTranslation();
  const initial = useMemo(
    () => new Set(result.entries.flatMap((e, i) => (e.alreadyDownloaded ? [] : [i]))),
    [result],
  );
  const [selected, setSelected] = useState<Set<number>>(initial);
  const [busy, setBusy] = useState(false);
  const isPlaylist = result.kind === "playlist";
  const done = result.entries.filter((e) => e.alreadyDownloaded).length;

  const toggle = (i: number) =>
    setSelected((s) => {
      const next = new Set(s);
      if (next.has(i)) next.delete(i);
      else next.add(i);
      return next;
    });

  return (
    <section className="overflow-hidden rounded-[10px] bg-[var(--glass)] shadow-[inset_0_2px_6px_rgba(0,0,0,.7)]">
      <div className="flex flex-wrap items-center gap-3 border-b border-white/10 px-4 py-3">
        <div className="min-w-0 flex-1">
          <p className="truncate font-semibold text-white">
            {(() => {
              const name = isPlaylist ? (result.title ?? t("preview.playlist")) : (result.entries[0]?.title ?? t("preview.video"));
              return <bdi dir={textDir(name)}>{name}</bdi>;
            })()}
          </p>
          <p className="truncate font-read text-xs text-[var(--amber)]">
            {isPlaylist && (
              <>
                {t("preview.videos", { count: result.entries.length })}
                {done > 0 && ` · ${t("preview.alreadyCount", { count: done })}`}
                {" · "}
              </>
            )}
            <bdi dir="ltr">{result.targetDir}</bdi>
          </p>
        </div>
        {isPlaylist && (
          <div className="flex gap-1">
            <button className="key min-h-7" onClick={() => setSelected(new Set(result.entries.map((_, i) => i)))}>
              {t("preview.all")}
            </button>
            <button className="key min-h-7" onClick={() => setSelected(new Set())}>
              {t("preview.none")}
            </button>
          </div>
        )}
        <button className="key" onClick={onCancel}>
          {t("preview.cancel")}
        </button>
        <button
          className="key key-go px-4"
          disabled={busy || selected.size === 0}
          onClick={async () => {
            setBusy(true);
            try {
              await onConfirm([...selected].sort((a, b) => a - b));
            } finally {
              setBusy(false);
            }
          }}
        >
          {isPlaylist ? t("preview.downloadN", { count: selected.size }) : t("preview.download")}
        </button>
      </div>

      <ul className={isPlaylist ? "scroll-quiet max-h-64 overflow-y-auto" : undefined}>
        {result.entries.map((e, i) => (
          <li key={`${e.videoId ?? e.url}-${i}`} className="border-b border-white/5 last:border-0">
            <label className="flex cursor-pointer items-center gap-3 px-4 py-2 hover:bg-white/5">
              {isPlaylist && <input type="checkbox" className="led-check" checked={selected.has(i)} onChange={() => toggle(i)} />}
              {e.thumbnailUrl ? (
                <img src={e.thumbnailUrl} alt="" loading="lazy" className="h-9 w-16 shrink-0 rounded object-cover opacity-90" />
              ) : (
                <div className="h-9 w-16 shrink-0 rounded bg-white/10" />
              )}
              <span className="min-w-0 flex-1 truncate text-sm text-white/90" title={e.title ?? e.url}>
                {e.playlistIndex != null && (
                  <span className="font-read text-[var(--amber)]">{String(e.playlistIndex).padStart(2, "0")} </span>
                )}
                <bdi dir={textDir(e.title)}>{e.title ?? e.url}</bdi>
              </span>
              {e.alreadyDownloaded && (
                <span className="shrink-0 font-read text-xs text-[var(--ok)]">{t("preview.already")}</span>
              )}
              <span className="shrink-0 font-read text-xs text-[var(--amber)]" dir="ltr">
                {formatDuration(e.durationS)}
              </span>
            </label>
          </li>
        ))}
      </ul>
    </section>
  );
}
