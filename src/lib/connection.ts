import type { Phase, Snapshot } from "./types";

export interface ConnectionStatus {
  connected: boolean;
  label: string;
  detail: string;
}

const WHILE_CONNECTED: Partial<Record<Phase, string>> = {
  loading: "Loading stats",
  inBattle: "In battle",
};

const WHILE_DISCONNECTED: Partial<Record<Phase, string>> = {
  needsInstall: "Game not found",
  needsApplicationId: "Setup needed",
  replaysDisabled: "Replays off",
};

export function connectionStatus(snapshot: Pick<Snapshot, "phase" | "connected">): ConnectionStatus {
  if (snapshot.connected) {
    return {
      connected: true,
      label: "Connected",
      detail: WHILE_CONNECTED[snapshot.phase] ?? "Waiting for battle",
    };
  }
  return {
    connected: false,
    label: "Not connected",
    detail: WHILE_DISCONNECTED[snapshot.phase] ?? "Replays folder unavailable",
  };
}
