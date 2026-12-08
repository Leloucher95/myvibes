import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface QueueItem {
  trackId: number | null;
  path: string;
  title: string;
  artist: string;
  album: string;
  duration: number;
  cover: string | null;
}

export type Repeat = "off" | "all" | "one";
export type Status = "stopped" | "playing" | "paused";

export interface PlayerState {
  status: Status;
  position: number;
  duration: number;
  volume: number;
  muted: boolean;
  shuffle: boolean;
  repeat: Repeat;
  index: number | null;
  current: QueueItem | null;
  deviceOk: boolean;
  device: string | null;
  /** Gain applied to the current track by volume normalisation, in dB; null = played untouched. */
  gainDb: number | null;
}

/** Mirrors `audio::Cmd` in Rust (serde tag = "type"). */
export type PlayerCmd =
  | { type: "setQueue"; items: QueueItem[]; start: number; play: boolean; position?: number }
  | { type: "append"; items: QueueItem[] }
  | { type: "playNext"; items: QueueItem[] }
  | { type: "remove"; index: number }
  | { type: "move"; from: number; to: number }
  | { type: "jump"; index: number }
  | { type: "play" | "pause" | "toggle" | "next" | "prev" | "stop" | "snapshot" }
  | { type: "seek"; secs: number }
  | { type: "seekBy"; secs: number }
  | { type: "volume"; value: number }
  | { type: "mute"; muted: boolean }
  | { type: "shuffle"; on: boolean }
  | { type: "repeat"; mode: Repeat }
  | { type: "analysis"; on: boolean }
  | { type: "normalize"; on: boolean }
  | { type: "eqBypass"; on: boolean }
  | { type: "eq"; settings: { enabled: boolean; preamp: number; bass: number; treble: number; bands: { freq: number; gain: number; q: number }[] } }
  | { type: "device"; name: string | null };

export const player = (cmd: PlayerCmd) => invoke<void>("player", { cmd });

export const getSetting = (key: string) => invoke<string | null>("get_setting", { key });
export const setSetting = (key: string, value: string) => invoke<void>("set_setting", { key, value });

export interface AppInfo { version: string; dataDir: string; portable: boolean }
export const appInfo = () => invoke<AppInfo>("app_info");
/** Shows the log file in the Explorer; resolves to its path. */
export const showLog = () => invoke<string>("show_log");

export const fileSrc = (path: string | null | undefined) => (path ? convertFileSrc(path) : null);

export function on<T>(event: string, cb: (payload: T) => void): Promise<UnlistenFn> {
  return listen<T>(event, (e) => cb(e.payload));
}
