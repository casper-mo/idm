import { create } from "zustand";

/** The link in the add bar, shared so the clipboard banner can fill it. */
interface DraftState {
  url: string;
  /** Bumped to ask the add bar to fetch the current url right away. */
  fetchToken: number;
  setUrl: (url: string) => void;
  useAndFetch: (url: string) => void;
}

export const useDraft = create<DraftState>((set) => ({
  url: "",
  fetchToken: 0,
  setUrl: (url) => set({ url }),
  useAndFetch: (url) => set((s) => ({ url, fetchToken: s.fetchToken + 1 })),
}));
