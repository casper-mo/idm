import { cn } from "@/lib/utils";

const SEGMENTS = 30;

interface Props {
  /** 0..1, or null when the size is unknown (shows a scanning sweep). */
  fraction: number | null;
  variant?: "amber" | "ok" | "fault";
  className?: string;
}

/** Segmented LED progress bar, like a tape deck's level meter. */
export function Meter({ fraction, variant = "amber", className }: Props) {
  const on = fraction == null ? 0 : Math.round(Math.min(1, Math.max(0, fraction)) * SEGMENTS);
  const scanning = fraction == null && variant === "amber";
  return (
    <div
      className={cn("segs", variant === "ok" && "segs-ok", variant === "fault" && "segs-fault", scanning && "segs-scan", className)}
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={fraction == null ? undefined : Math.round(fraction * 100)}
    >
      {Array.from({ length: SEGMENTS }, (_, i) => (
        <i key={i} className={i < on ? "on" : undefined} style={scanning ? { animationDelay: `${i * 40}ms` } : undefined} />
      ))}
    </div>
  );
}
