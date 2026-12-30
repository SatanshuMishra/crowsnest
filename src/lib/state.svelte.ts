import { resolveTheme } from "./appearance";
import { backend } from "./backend";
import type { SetupAudience } from "./intro";
import type { AppInfo, Settings, ShipLog, Snapshot } from "./types";

export type View = "monitor" | "log" | "settings" | "columns" | "chart";

export interface PendingSetting {
  key: string;
  marked: boolean;
}

export type SaveSettings = (settings: Settings) => Promise<Settings>;

export class SettingsStore {
  #current = $state<Settings | null>(null);
  #saveError = $state<string | null>(null);
  #saved: Settings | null = null;
  #latest = 0;
  #turn: Promise<unknown> = Promise.resolve();
  readonly #save: SaveSettings;

  constructor(save: SaveSettings) {
    this.#save = save;
  }

  get current(): Settings | null {
    return this.#current;
  }

  get saveError(): string | null {
    return this.#saveError;
  }

  load(settings: Settings): void {
    this.#current = settings;
    this.#saved = settings;
  }

  async update(change: Partial<Settings>): Promise<boolean> {
    if (!this.#current) {
      return false;
    }
    const request = this.#latest + 1;
    const next: Settings = { ...this.#current, ...change };
    this.#latest = request;
    this.#current = next;
    try {
      this.#saved = await this.#saveInTurn(next);
      this.#settle(request, null);
      return true;
    } catch (error) {
      this.#settle(request, String(error));
      return false;
    }
  }

  #saveInTurn(settings: Settings): Promise<Settings> {
    const saving = this.#turn.then(() => this.#save(settings));
    this.#turn = saving.catch(() => undefined);
    return saving;
  }

  #settle(request: number, error: string | null): void {
    if (request === this.#latest) {
      this.#current = this.#saved;
      this.#saveError = error;
    }
  }
}

class AppStore {
  snapshot = $state<Snapshot | null>(null);
  log = $state.raw<ShipLog | null>(null);
  info = $state<AppInfo | null>(null);
  view = $state<View>("monitor");
  systemDark = $state(true);
  setup = $state<SetupAudience | null>(null);
  pendingSetting = $state.raw<PendingSetting | null>(null);
  readonly #settings = new SettingsStore(backend.saveSettings);

  get settings(): Settings | null {
    return this.#settings.current;
  }

  get saveError(): string | null {
    return this.#settings.saveError;
  }

  get theme(): "dark" | "light" {
    return resolveTheme(this.settings?.theme ?? "system", this.systemDark);
  }

  async start(): Promise<() => void> {
    const listeners = await Promise.all([
      backend.onSnapshot((next) => {
        this.snapshot = next;
      }),
      backend.onShipLog((next) => {
        this.log = next;
      }),
    ]);
    const [snapshot, settings, info, log] = await Promise.all([
      backend.snapshot(),
      backend.settings(),
      backend.appInfo(),
      backend.shipLog(),
    ]);
    this.snapshot = this.snapshot ?? snapshot;
    this.log = this.log ?? log;
    this.#settings.load(settings);
    this.info = info;
    return () => listeners.forEach((stop) => stop());
  }

  update(change: Partial<Settings>): Promise<boolean> {
    return this.#settings.update(change);
  }

  revealSetting(key: string): void {
    this.pendingSetting = { key, marked: true };
    this.view = "settings";
  }

  leaveColumns(): void {
    this.pendingSetting = { key: "columns", marked: false };
    this.view = "settings";
  }
}

export const app = new AppStore();
