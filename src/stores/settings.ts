import { create } from "zustand";
import { api, type Settings } from "@/lib/api";

interface SettingsState {
  settings: Settings | null;
  load: () => Promise<void>;
  update: (patch: Partial<Settings>) => Promise<void>;
}

export const useSettings = create<SettingsState>((set, get) => ({
  settings: null,
  load: async () => set({ settings: await api.getSettings() }),
  update: async (patch) => {
    const current = get().settings;
    if (!current) return;
    const next = { ...current, ...patch };
    set({ settings: next }); // optimistic
    set({ settings: await api.setSettings(next) });
  },
}));
