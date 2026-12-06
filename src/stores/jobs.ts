import { create } from "zustand";
import { api, type Job, type ProgressEvent } from "@/lib/api";

/** Live-only numbers that are never stored in the database. */
export interface Live {
  fraction: number | null;
  speedBps: number | null;
  etaS: number | null;
  totalBytes: number | null;
}

interface JobsState {
  jobs: Record<string, Job>;
  live: Record<string, Live>;
  loaded: boolean;
  load: () => Promise<void>;
  upsert: (job: Job) => void;
  remove: (id: string) => void;
  applyProgress: (e: ProgressEvent) => void;
  /** Hides finished jobs from the Queue tab (they stay in History). */
  clearFinished: () => void;
}

// Mirrors what Rust reports. React never decides a job's state itself.
export const useJobs = create<JobsState>((set) => ({
  jobs: {},
  live: {},
  loaded: false,
  load: async () => {
    const list = await api.listJobs(false);
    set({ jobs: Object.fromEntries(list.map((j) => [j.id, j])), loaded: true });
  },
  upsert: (job) =>
    set((s) => {
      const jobs = { ...s.jobs };
      // The Queue tab shows unfinished jobs; finished ones live in History.
      if (job.status === "done" && !s.jobs[job.id]) return s;
      jobs[job.id] = job;
      const live = { ...s.live };
      if (job.status !== "downloading" && job.status !== "merging") delete live[job.id];
      return { jobs, live };
    }),
  remove: (id) =>
    set((s) => {
      const { [id]: _gone, ...jobs } = s.jobs;
      const { [id]: _l, ...live } = s.live;
      return { jobs, live };
    }),
  clearFinished: () =>
    set((s) => ({ jobs: Object.fromEntries(Object.entries(s.jobs).filter(([, j]) => j.status !== "done")) })),
  applyProgress: (e) =>
    set((s) => ({
      live: {
        ...s.live,
        [e.id]: { fraction: e.fraction, speedBps: e.speedBps, etaS: e.etaS, totalBytes: e.totalBytes },
      },
    })),
}));

export const sortedJobs = (jobs: Record<string, Job>) =>
  Object.values(jobs).sort((a, b) => a.position - b.position);
