import { create } from "zustand";
import type { ErrorCode, JobStatus, Preset, ProgressEvent, StatusEvent } from "@/lib/api";

export interface Job {
  id: string;
  url: string;
  preset: Preset;
  status: JobStatus | "starting";
  title?: string;
  fraction: number | null;
  speedBps: number | null;
  etaS: number | null;
  totalBytes: number | null;
  filePath?: string;
  errorCode?: ErrorCode;
  errorDetail?: string;
}

interface JobsState {
  jobs: Job[];
  add: (job: Pick<Job, "id" | "url" | "preset">) => void;
  applyProgress: (e: ProgressEvent) => void;
  applyStatus: (e: StatusEvent) => void;
  clearFinished: () => void;
}

const patch = (jobs: Job[], id: string, fn: (j: Job) => Partial<Job>) =>
  jobs.map((j) => (j.id === id ? { ...j, ...fn(j) } : j));

// Mirrors what Rust reports. React never decides a job's state itself.
export const useJobs = create<JobsState>((set) => ({
  jobs: [],
  add: (job) =>
    set((s) => ({
      jobs: [
        { ...job, status: "starting", fraction: 0, speedBps: null, etaS: null, totalBytes: null },
        ...s.jobs,
      ],
    })),
  applyProgress: (e) =>
    set((s) => ({
      jobs: patch(s.jobs, e.id, () => ({
        fraction: e.fraction,
        speedBps: e.speedBps,
        etaS: e.etaS,
        totalBytes: e.totalBytes,
      })),
    })),
  applyStatus: (e) =>
    set((s) => ({
      jobs: patch(s.jobs, e.id, (j) => ({
        status: e.status,
        title: e.title ?? j.title,
        filePath: e.filePath ?? j.filePath,
        errorCode: e.errorCode,
        errorDetail: e.errorDetail,
        fraction: e.status === "done" ? 1 : j.fraction,
      })),
    })),
  clearFinished: () =>
    set((s) => ({ jobs: s.jobs.filter((j) => j.status !== "done" && j.status !== "failed") })),
}));
