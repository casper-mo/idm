import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import type { ProbeResult } from "@/lib/api";
import { cn, formatDuration } from "@/lib/utils";
import { linkBtn, primaryBtn } from "@/components/ui";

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

  const toggle = (i: number) =>
    setSelected((s) => {
      const next = new Set(s);
      if (next.has(i)) next.delete(i);
      else next.add(i);
      return next;
    });

  const done = result.entries.filter((e) => e.alreadyDownloaded).length;

  return (
    <div className="rounded-xl border border-neutral-200 bg-neutral-50 dark:border-neutral-800 dark:bg-neutral-950">
      <div className="flex flex-wrap items-center gap-3 border-b border-neutral-200 px-4 py-3 dark:border-neutral-800">
        <div className="min-w-0 flex-1">
          <p className="truncate font-medium">
            {isPlaylist ? (result.title ?? t("preview.playlist")) : (result.entries[0]?.title ?? t("preview.video"))}
          </p>
          <p className="truncate text-xs text-neutral-500" title={result.targetDir}>
            {isPlaylist && (
              <>
                {t("preview.videos", { count: result.entries.length })}
                {done > 0 && ` · ${t("preview.alreadyCount", { count: done })}`}
                {" · "}
              </>
            )}
            <span dir="ltr">{result.targetDir}</span>
          </p>
        </div>
        {isPlaylist && (
          <div className="flex gap-2 text-xs">
            <button className={linkBtn} onClick={() => setSelected(new Set(result.entries.map((_, i) => i)))}>
              {t("preview.all")}
            </button>
            <button className={linkBtn} onClick={() => setSelected(new Set())}>
              {t("preview.none")}
            </button>
          </div>
        )}
        <button onClick={onCancel} className="text-sm text-neutral-500 hover:underline">
          {t("preview.cancel")}
        </button>
        <button
          disabled={busy || selected.size === 0}
          onClick={async () => {
            setBusy(true);
            try {
              await onConfirm([...selected].sort((a, b) => a - b));
            } finally {
              setBusy(false);
            }
          }}
          className={primaryBtn}
        >
          {isPlaylist ? t("preview.downloadN", { count: selected.size }) : t("preview.download")}
        </button>
      </div>

      <ul className={cn("divide-y divide-neutral-200 dark:divide-neutral-800", isPlaylist && "max-h-72 overflow-y-auto")}>
        {result.entries.map((e, i) => (
          <li key={`${e.videoId ?? e.url}-${i}`}>
            <label className="flex cursor-pointer items-center gap-3 px-4 py-2 hover:bg-white dark:hover:bg-neutral-900">
              {isPlaylist && (
                <input
                  type="checkbox"
                  checked={selected.has(i)}
                  onChange={() => toggle(i)}
                  className="size-4 accent-blue-600"
                />
              )}
              {e.thumbnailUrl ? (
                <img src={e.thumbnailUrl} alt="" loading="lazy" className="h-10 w-16 shrink-0 rounded object-cover" />
              ) : (
                <div className="h-10 w-16 shrink-0 rounded bg-neutral-200 dark:bg-neutral-800" />
              )}
              <span className="min-w-0 flex-1 truncate text-sm" title={e.title ?? e.url}>
                {e.playlistIndex != null && <span className="text-neutral-400 tabular-nums">{e.playlistIndex}. </span>}
                <bdi>{e.title ?? e.url}</bdi>
              </span>
              {e.alreadyDownloaded && (
                <span className="shrink-0 rounded bg-green-100 px-1.5 py-0.5 text-xs text-green-800 dark:bg-green-950 dark:text-green-300">
                  {t("preview.already")}
                </span>
              )}
              <span className="shrink-0 text-xs text-neutral-500 tabular-nums" dir="ltr">
                {formatDuration(e.durationS)}
              </span>
            </label>
          </li>
        ))}
      </ul>
    </div>
  );
}
