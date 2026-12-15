<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { invoke } from "@tauri-apps/api/core";
  import { Circle, Disc3, ExternalLink, FolderOpen, Maximize2, RotateCcw, Square, Wrench, X } from "@lucide/svelte";
  import Button from "../ui/Button.svelte";
  import Select from "../ui/Select.svelte";
  import Help from "../ui/Help.svelte";
  import Cover from "../Cover.svelte";
  import { coverArt } from "../genCover";
  import { lib, toItem, type Track } from "../library.svelte";
  import { ps } from "../player.svelte";
  import { formatTime } from "../format";
  import { getSetting, setSetting, type QueueItem } from "../api";
  import { active } from "../appearance.svelte";
  import { openImmersive } from "../immersive.svelte";
  import { dl, dlState, refreshTools } from "../downloads.svelte";
  import { toast } from "../toast.svelte";
  import { studio, record, cancelCountdown, stopRecording, busy, phaseLabel, QUALITIES } from "../studio.svelte";

  let query = $state("");
  let results = $state<Track[]>([]);
  let chosen = $state<QueueItem | null>(null);
  let quality = $state("balanced");
  let dest = $state("");
  let countdown = $state(true);
  let installing = $state(false);

  const working = $derived(busy(studio.phase));
  const ffmpegMissing = $derived(dlState.tools !== null && !dlState.tools.ffmpeg);

  refreshTools();
  Promise.all([getSetting("studio.quality"), getSetting("studio.dest"), getSetting("studio.countdown")]).then(([q, d, c]) => {
    if (q && QUALITIES.some((x) => x.value === q)) quality = q;
    dest = d ?? "";
    countdown = c !== "0";
  });

  // Search as the user types, without flooding the database.
  $effect(() => {
    const q = query.trim();
    if (!q) return void (results = []);
    const t = setTimeout(() => lib.tracks({ query: q }).then((r) => (results = r.filter((x) => !x.missing).slice(0, 8))), 200);
    return () => clearTimeout(t);
  });

  function pick(t: QueueItem) {
    chosen = t;
    query = "";
  }

  async function pickDest() {
    const d = await open({ directory: true, title: "Dossier où enregistrer les vidéos" });
    if (typeof d === "string") {
      dest = d;
      await setSetting("studio.dest", d);
    }
  }

  async function install() {
    installing = true;
    try {
      await dl.installTools();
      toast("FFmpeg installé et vérifié (SHA-256).", "success");
    } catch (e) {
      toast(String(e), "error", 10000);
    } finally {
      installing = false;
      dlState.toolsProgress = null;
      refreshTools();
    }
  }

  const start = () => chosen && record(chosen, { quality, dest, countdown });
  const reveal = (openIt: boolean) => studio.path && invoke("studio_reveal", { path: studio.path, open: openIt }).catch((e) => toast(String(e), "error"));
</script>

<section>
  <header>
    <h1>Studio</h1>
    <p class="dim">Enregistre un morceau en entier dans le mode plein écran de Myvibes, tel qu'il s'affiche, en vidéo MP4.</p>
  </header>

  <div class="block">
    <h2>Morceau</h2>
    <div class="row">
      <input type="search" class="find" placeholder="Un titre, un artiste, un album…" aria-label="Chercher un morceau" bind:value={query} disabled={working} />
      <Button disabled={working || !ps.current} onclick={() => ps.current && pick(ps.current)}><Disc3 size={14} /> Morceau en cours</Button>
    </div>
    {#if results.length}
      <ul class="results" aria-label="Résultats">
        {#each results as t (t.id)}
          <li>
            <button class="hit" onclick={() => pick(toItem(t))}>
              <Cover path={t.cover} size={32} {...coverArt(t)} />
              <span class="ellipsis"><strong>{t.title}</strong> <span class="dim">— {t.artist}</span></span>
              <span class="dim">{formatTime(t.duration)}</span>
            </button>
          </li>
        {/each}
      </ul>
    {:else if query.trim()}
      <p class="dim small">Aucun morceau trouvé.</p>
    {/if}
    {#if chosen}
      <div class="card">
        <Cover path={chosen.cover} size={96} {...coverArt(chosen)} />
        <div class="meta">
          <strong class="title">{chosen.title}</strong>
          <span>{chosen.artist || "Artiste inconnu"}</span>
          <span class="dim">{chosen.album}</span>
          <span class="dim">Durée : {formatTime(chosen.duration)}</span>
        </div>
      </div>
    {:else}
      <p class="dim small">Choisissez un morceau de votre bibliothèque.</p>
    {/if}
  </div>

  <div class="block">
    <h2>Rendu</h2>
    <div class="grid">
      <span>Thème</span>
      <div class="row">
        <span>{active()?.name ?? "Thème intégré"}</span>
        <Button disabled={working} onclick={openImmersive}><Maximize2 size={14} /> Aperçu plein écran</Button>
      </div>
    </div>
    <p class="dim small">La vidéo montre exactement le mode plein écran du thème actif (Échap pour revenir de l'aperçu). Pour en changer : Réglages › Apparence.</p>
  </div>

  <div class="block">
    <h2>Vidéo</h2>
    <div class="grid">
      <div class="name"><label for="studio-quality">Qualité</label><Help id="studio.quality" /></div>
      <Select id="studio-quality" value={quality} options={QUALITIES} onchange={(v) => { quality = v; setSetting("studio.quality", v); }} />
      <span>Dossier</span>
      <div class="row">
        <span class="path ellipsis" title={dest}>{dest || "Vidéos\\Myvibes (par défaut)"}</span>
        <Button disabled={working} onclick={pickDest}><FolderOpen size={14} /> Choisir</Button>
      </div>
    </div>
    <label class="check"><input type="checkbox" checked={countdown} onchange={(e) => { countdown = e.currentTarget.checked; setSetting("studio.countdown", countdown ? "1" : "0"); }} /> Compte à rebours de 3 secondes avant le plein écran</label>
  </div>

  {#if ffmpegMissing}
    <div class="block notice" role="status">
      <p>FFmpeg est nécessaire pour enregistrer une vidéo.</p>
      <div><Button disabled={installing} onclick={install}><Wrench size={14} /> {installing ? "Installation…" : "Installer FFmpeg"}</Button></div>
    </div>
  {/if}

  <div class="block">
    <div class="row">
      <Button variant="primary" disabled={!chosen || working || ffmpegMissing} onclick={start}><Circle size={14} /> Enregistrer la vidéo</Button>
      {#if studio.phase === "countdown"}
        <Button onclick={cancelCountdown}><X size={14} /> Annuler</Button>
      {:else if studio.phase === "recording"}
        <Button variant="danger" onclick={() => stopRecording("arrêté depuis le Studio")}><Square size={14} /> Arrêter</Button>
      {/if}
    </div>
    <p class="dim small">Pendant l'enregistrement, laissez Myvibes au premier plan. Échap, la pause ou un saut dans le morceau arrêtent l'enregistrement : la vidéo est gardée, marquée incomplète. La progression s'affiche sur le bouton de Myvibes dans la barre des tâches.</p>

    <div aria-live="polite">
      {#if studio.phase === "countdown"}
        <p class="count">{studio.count}</p>
      {:else if studio.phase !== "idle"}
        <p><strong>{phaseLabel(studio.phase)}</strong></p>
      {/if}
      {#if studio.phase === "recording"}
        <progress max={ps.duration || 1} value={ps.position} aria-label="Progression de l'enregistrement"></progress>
        <p class="dim small">{formatTime(ps.position)} / {formatTime(ps.duration)}</p>
      {:else if studio.phase === "done" && studio.path}
        <p class="ellipsis" title={studio.path}>{studio.path}</p>
        {#if studio.incomplete}
          <p class="warn">Vidéo incomplète : {studio.reason ?? "enregistrement interrompu"}.</p>
        {/if}
        <div class="row">
          <Button onclick={() => reveal(true)}><ExternalLink size={14} /> Ouvrir la vidéo</Button>
          <Button onclick={() => reveal(false)}><FolderOpen size={14} /> Ouvrir le dossier</Button>
          <Button disabled={!chosen} onclick={start}><RotateCcw size={14} /> Recommencer</Button>
        </div>
      {:else if studio.phase === "error"}
        <p class="error" role="alert">{studio.message}</p>
      {/if}
    </div>
  </div>

  <p class="dim small">Avant de publier une vidéo, assurez-vous d'avoir les droits sur la musique et sur les paroles.</p>
</section>

<style>
  section { height: 100%; overflow-y: auto; display: flex; flex-direction: column; gap: var(--space-5); max-width: 760px; }
  header { display: flex; flex-direction: column; gap: var(--space-1); }
  h1 { font-size: calc(var(--font-size-base) * 28 / 14); }
  h2 { font-size: calc(var(--font-size-base) * 16 / 14); }
  .block { display: flex; flex-direction: column; gap: var(--space-2); }
  .grid { display: grid; grid-template-columns: var(--form-label, 240px) minmax(0, 1fr); gap: var(--space-2) var(--space-4); align-items: center; }
  .name { display: flex; align-items: center; gap: var(--space-1); }
  .row { display: flex; align-items: center; gap: var(--space-2); flex-wrap: wrap; min-width: 0; }
  .path { flex: 1; min-width: 0; }
  .find {
    flex: 1;
    min-width: 200px;
    min-height: var(--hit);
    padding: 0 var(--space-3);
    border-radius: var(--radius-s);
    border: 1px solid var(--c-border);
    background: var(--surface-2);
    color: inherit;
    font: inherit;
  }
  .results { list-style: none; display: flex; flex-direction: column; gap: var(--space-1); }
  .hit {
    width: 100%;
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-1) var(--space-2);
    border: 0;
    border-radius: var(--radius-s);
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .hit:hover { background: var(--surface-2); }
  .card { display: flex; gap: var(--space-4); align-items: center; padding: var(--space-3); border-radius: var(--radius-m); background: var(--surface-2); border: 1px solid var(--c-border); }
  .meta { display: flex; flex-direction: column; gap: var(--space-1); min-width: 0; }
  .title { font-size: calc(var(--font-size-base) * 18 / 14); }
  .check { display: flex; align-items: center; gap: var(--space-2); }
  .notice { padding: var(--space-3); border-radius: var(--radius-m); border: 1px solid var(--c-border); background: var(--surface-2); }
  .small { font-size: calc(var(--font-size-base) * 12 / 14); }
  .count { font-size: calc(var(--font-size-base) * 48 / 14); font-weight: 700; }
  progress { width: 100%; accent-color: var(--c-accent); }
  .warn { font-weight: 600; }
  .error { color: var(--c-danger); }
</style>
