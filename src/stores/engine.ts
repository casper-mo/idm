import { create } from "zustand";
import { api, type EngineStatus, type EngineUpdate } from "@/lib/api";

interface EngineState {
  status: EngineStatus | null;
  lastUpdate: EngineUpdate | null;
  refresh: () => Promise<void>;
  update: () => Promise<EngineUpdate>;
  setLastUpdate: (u: EngineUpdate) => void;
}

export const useEngine = create<EngineState>((set, get) => ({
  status: null,
  lastUpdate: null,
  refresh: async () => set({ status: await api.engineStatus() }),
  update: async () => {
    const result = await api.updateEngine();
    set({ lastUpdate: result });
    await get().refresh();
    return result;
  },
  setLastUpdate: (u) => {
    set({ lastUpdate: u });
    if (u.state !== "checking") void get().refresh();
  },
}));
