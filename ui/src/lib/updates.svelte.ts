import { check, type Update } from "@tauri-apps/plugin-updater";
import { getSetting, setSetting } from "./api";
import { toast } from "./toast.svelte";

/** App updates: signed (minisign) packages checked against the public key in tauri.conf.json. */
export const upd = $state({
  checking: false,
  installing: false,
  /** Bytes downloaded / total while installing. */
  done: 0,
  total: 0,
  available: null as null | { version: string; notes: string; date: string | null },
  checkedAt: null as number | null,
});

let pending: Update | null = null;
const DAY = 24 * 3600;

export async function checkUpdates(manual = false) {
  if (upd.checking || upd.installing) return;
  upd.checking = true;
  try {
    pending = await check();
    upd.available = pending ? { version: pending.version, notes: pending.body ?? "", date: pending.date ?? null } : null;
    upd.checkedAt = Math.floor(Date.now() / 1000);
    await setSetting("updates.checkedAt", String(upd.checkedAt));
    if (pending) toast(`Myvibes ${pending.version} est disponible (Réglages › À propos).`, "info", 10000);
    else if (manual) toast("Myvibes est à jour.", "success");
  } catch (e) {
    // Offline or no published release yet: silent when automatic.
    if (manual) toast(`Vérification impossible : ${e}`, "error", 8000);
  } finally {
    upd.checking = false;
  }
}

/** Downloads, verifies the signature, then runs the installer (the app closes and restarts). */
export async function installUpdate() {
  if (!pending || upd.installing) return;
  upd.installing = true;
  upd.done = 0;
  upd.total = 0;
  try {
    await pending.downloadAndInstall((ev) => {
      if (ev.event === "Started") upd.total = ev.data.contentLength ?? 0;
      else if (ev.event === "Progress") upd.done += ev.data.chunkLength;
    });
  } catch (e) {
    toast(`Mise à jour impossible : ${e}`, "error", 10000);
    upd.installing = false;
  }
}

/** Automatic check at most once a day; never for the portable edition (it updates by replacing its folder). */
export async function initUpdates(portable: boolean) {
  const last = Number((await getSetting("updates.checkedAt")) ?? 0);
  upd.checkedAt = last || null;
  if (!portable && Date.now() / 1000 - last > DAY) await checkUpdates(false);
}
