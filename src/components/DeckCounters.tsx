import { useTranslation } from "react-i18next";
import { useJobs } from "@/stores/jobs";
import { formatBytes } from "@/lib/utils";

function clock(s: number | null): string {
  if (s == null) return "--:--:--";
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  return [h, m, sec].map((n) => String(n).padStart(2, "0")).join(":");
}

/** The deck's two big LCD readouts: total speed and time until the running downloads finish. */
export function DeckCounters() {
  const { t } = useTranslation();
  const { jobs, live } = useJobs();
  const running = Object.values(jobs).filter((j) => j.status === "downloading");
  const speed = running.reduce((sum, j) => sum + (live[j.id]?.speedBps ?? 0), 0);
  const etas = running.map((j) => live[j.id]?.etaS).filter((x): x is number => x != null);
  const remaining = etas.length ? Math.max(...etas) : null;

  return (
    <div className="ms-auto flex gap-3.5" dir="ltr" aria-live="off">
      <div className="lcd min-w-[130px] px-3 py-1.5">
        <span className="lcd-caption">{t("deck.speed")}</span>
        <b className="text-2xl font-normal">{running.length ? `${formatBytes(speed)}/s` : t("deck.idle")}</b>
      </div>
      <div className="lcd min-w-[130px] px-3 py-1.5">
        <span className="lcd-caption">{t("deck.remaining")}</span>
        <b className="text-2xl font-normal">{clock(remaining)}</b>
      </div>
    </div>
  );
}
