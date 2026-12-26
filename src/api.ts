import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { tr } from "./lib/i18n";

export type Tier = "BRONZE" | "SILVER" | "GOLD" | "PLATINUM";

export interface Trophy {
  id: number;
  set_id: string;
  slug: string;
  title: string;
  description: string;
  tier: Tier;
  unlock_type: "INSTANT" | "PROGRESS";
  target_value: number;
  is_hidden: boolean;
  is_base_game: boolean;
  current_progress: number;
  unlocked_at: number | null;
  tampered: boolean;
  pinned: boolean;
  icon: string | null;
  sound: string | null;
  screenshot: string | null;
  clip: string | null;
}

export interface TrophySet {
  id: string;
  title: string;
  banner: string | null;
  playtime_seconds: number;
  trophies: Trophy[];
}

export interface Profile {
  id: number;
  player_name: string;
  points: number;
  level: number;
  level_points: number;
  level_target: number;
  rank: Tier;
  earned: Record<Tier, number>;
}

export interface PlayerProfile {
  id: number;
  name: string;
  active: boolean;
}

export interface Game {
  id: string;
  title: string;
  set_id: string | null;
  ignored: boolean;
  running: boolean;
  seconds: number;
  last_played: number;
}

export interface SessionEvent {
  type: "session_start" | "session_stop";
  game_id: string;
  title: string;
  started_at: number;
  seconds: number;
}

export interface Watcher {
  id: string;
  name: string;
  log: string;
  enabled: boolean;
}

export interface WatcherTest {
  lines: number;
  hits: { line: string; event: string; amount: number; problem: string | null }[];
}

export interface Settings {
  port: number;
  hotkey_main: string;
  hotkey_hud: string;
  popup_overlay: boolean;
  do_not_disturb: boolean;
  platinum_screenshot: boolean;
  screenshot_banner: boolean;
  platinum_clip: boolean;
  close_to_tray: boolean;
  hud_visible: boolean;
  hud_locked: boolean;
  launcher_tracking: boolean;
  session_popups: boolean;
  collect_saves: boolean;
  watcher_folders: string[];
}

export interface State {
  sets: TrophySet[];
  profile: Profile;
  profiles: PlayerProfile[];
  games: Game[];
  settings: Settings;
  warnings: string[];
  data_dir: string;
}

export const TIER_NAME: Record<Tier, string> = {
  BRONZE: "Bronze",
  SILVER: tr("Silber", "Silver"),
  GOLD: "Gold",
  PLATINUM: tr("Platin", "Platinum"),
};

let dataDir = "";

export async function getState() {
  const state = await invoke<State>("get_state");
  dataDir = state.data_dir;
  return state;
}

/** Adresse einer Datei im Datenordner. Vorher muss `getState` einmal gelaufen sein. */
export const fileUrl = (folder: "sets" | "screenshots", file: string) => convertFileSrc(`${dataDir}/${folder}/${file}`);

export const takeUnlocks = () => invoke<Trophy[]>("take_unlocks");
export const showOverlay = (visible: boolean) => invoke<void>("show_overlay", { visible });
export const emitEvent = (setId: string, eventKey: string, amount: number) =>
  invoke<void>("emit_event", { setId, eventKey, amount });
export const resetDemo = () => invoke<void>("reset_demo");
export const revealTrophy = (trophyId: number) => invoke<Trophy>("reveal_trophy", { trophyId });
export const setPinned = (trophyId: number, pinned: boolean) => invoke<void>("set_pinned", { trophyId, pinned });
export const updateSettings = (patch: Partial<Settings>) => invoke<void>("update_settings", { patch });
export const saveBanner = (trophyId: number, png: Uint8Array) =>
  invoke<void>("save_banner", png, { headers: { "trophy-id": String(trophyId) } });
export const saveCard = (name: string, png: Uint8Array) =>
  invoke<string>("save_card", png, { headers: { "card-name": encodeURIComponent(name) } });

export const createProfile = (name: string) => invoke<number>("create_profile", { name });
export const renameProfile = (id: number, name: string) => invoke<void>("rename_profile", { id, name });
export const switchProfile = (id: number) => invoke<void>("switch_profile", { id });
export const deleteProfile = (id: number) => invoke<void>("delete_profile", { id });
export const linkGame = (gameId: string, setId: string | null, ignored: boolean) =>
  invoke<void>("link_game", { gameId, setId, ignored });
export const listWatchers = () => invoke<Watcher[]>("list_watchers");
export const testWatcher = (id: string, sample: string | null) => invoke<WatcherTest>("test_watcher", { id, sample });
