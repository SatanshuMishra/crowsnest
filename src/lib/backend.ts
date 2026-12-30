import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppInfo,
  CaptainImpacts,
  CaptainReport,
  ClanRatings,
  ClanReport,
  GameInstall,
  Region,
  Settings,
  ShipLog,
  SkillCatalog,
  Snapshot,
} from "./types";

export const SNAPSHOT_EVENT = "snapshot";
export const SHIP_LOG_EVENT = "ship-log";
export const CLAN_RATINGS_EVENT = "clan-ratings";

export const backend = {
  snapshot: () => invoke<Snapshot>("snapshot"),
  settings: () => invoke<Settings>("settings"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  detectInstalls: () => invoke<GameInstall[]>("detect_installs"),
  inspectInstall: (path: string) => invoke<GameInstall>("inspect_install", { path }),
  verifyApplicationId: (applicationId: string, region: Region) =>
    invoke<void>("verify_application_id", { applicationId, region }),
  refresh: () => invoke<void>("refresh"),
  appInfo: () => invoke<AppInfo>("app_info"),
  openLogFolder: () => invoke<void>("open_log_folder"),
  captainReport: () => invoke<CaptainReport>("captain_report"),
  skillCatalog: (build: number) => invoke<SkillCatalog>("skill_catalog", { build }),
  captainImpacts: () => invoke<CaptainImpacts>("captain_impacts"),
  shipLog: () => invoke<ShipLog>("ship_log"),
  refreshShipLog: () => invoke<void>("refresh_ship_log"),
  clanReport: (clanId: number, region: Region, visit: number) =>
    invoke<ClanReport>("clan_report", { clanId, region, visit }),
  leaveClan: (visit: number) => invoke<void>("leave_clan", { visit }),
  onShipLog: (handler: (log: ShipLog) => void): Promise<UnlistenFn> =>
    listen<ShipLog>(SHIP_LOG_EVENT, (event) => handler(event.payload)),
  onClanRatings: (handler: (ratings: ClanRatings) => void): Promise<UnlistenFn> =>
    listen<ClanRatings>(CLAN_RATINGS_EVENT, (event) => handler(event.payload)),
  onSnapshot: (handler: (snapshot: Snapshot) => void): Promise<UnlistenFn> =>
    listen<Snapshot>(SNAPSHOT_EVENT, (event) => handler(event.payload)),
};
