import { on, player, type PlayerState, type QueueItem } from "./api";
import { toast } from "./toast.svelte";

/** Mirror of the Rust engine state. Rust is the source of truth: nothing here is simulated. */
export const ps = $state<PlayerState>({
  status: "stopped",
  position: 0,
  duration: 0,
  volume: 0.8,
  muted: false,
  shuffle: false,
  repeat: "off",
  index: null,
  current: null,
  deviceOk: true,
  device: null,
  gainDb: null,
});

export const queue = $state<{ items: QueueItem[]; index: number | null }>({ items: [], index: null });

export async function initPlayer() {
  await on<PlayerState>("player://state", (s) => Object.assign(ps, s));
  await on<{ items: QueueItem[]; index: number | null }>("player://queue", (q) => {
    queue.items = q.items;
    queue.index = q.index;
  });
  await on<string>("player://error", (msg) => toast(msg, "error", 8000));
  // The engine may already be playing (UI reloaded): ask it for everything.
  await player({ type: "snapshot" });
}

export function playItems(items: QueueItem[], start = 0) {
  if (items.length) player({ type: "setQueue", items, start, play: true });
}
