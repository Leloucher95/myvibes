<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onDestroy } from "svelte";
  import { ArrowRight, Copy, Search, Trash2, Undo2 } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import Modal from "./ui/Modal.svelte";
  import TrackMenu, { type MenuEntry } from "./TrackMenu.svelte";
  import { on } from "./api";
  import { canCheck, copyLabel, groupLabel, titleRequests, trashMessage, type DupGroup, type Titles, type TrashReport } from "./cleanup";
  import { formatBytes, formatTime, quality } from "./format";
  import { libState, toItem, type Track } from "./library.svelte";
  import { playItems } from "./player.svelte";
  import { toast } from "./toast.svelte";

  let titles = $state<Titles | null>(null);
  let undoable = $state(0);
  let checked = $state(new Set<number>());
  let typed = $state<Record<number, string>>({});
  let confirmUndo = $state(false);

  let groups = $state<DupGroup[] | null>(null);
  let searching = $state(false);
  let progress = $state<[number, number]>([0, 0]);
  let selected = $state(new Set<number>());
  let confirmTrash = $state(false);

  const requests = $derived(titles ? titleRequests(titles.rows, checked, typed) : []);
  const toTrash = $derived((groups ?? []).flatMap((g) => g.tracks).filter((t) => selected.has(t.track.id)));
  const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;

  async function scanTitles() {
    try {
      titles = await invoke<Titles>("cleanup_titles");
      undoable = titles.undoable;
      // A proposal read in the file's own tags starts checked; nothing else is decided for the user.
      checked = new Set(titles.rows.filter((r) => r.proposal).map((r) => r.track.id));
      typed = {};
    } catch (e) {
      toast(String(e), "error");
    }
  }

  // What can be undone is known before any search.
  invoke<Titles>("cleanup_titles").then((t) => (undoable = t.undoable)).catch(() => {});

  function toggle(set: Set<number>, id: number): Set<number> {
    const next = new Set(set);
    if (!next.delete(id)) next.add(id);
    return next;
  }

  async function applyTitles() {
    try {
      const done = await invoke<number>("cleanup_apply_titles", { requests });
      toast(`${done} titre(s) corrigé(s) dans la bibliothèque. Les fichiers n'ont pas changé.`, "success");
      // The list reloads when Rust reports the change (`library://changed`).
    } catch (e) {
      toast(String(e), "error");
    }
  }

  async function undoTitles() {
    confirmUndo = false;
    try {
      const done = await invoke<number>("cleanup_undo_titles");
      toast(`${done} titre(s) remis comme avant le nettoyage.`, "success");
      await scanTitles();
    } catch (e) {
      toast(String(e), "error");
    }
  }

  const stop = on<[number, number]>("cleanup://progress", (p) => (progress = p));
  onDestroy(() => stop.then((off) => off()));

  async function findDupes() {
    searching = true;
    progress = [0, 0];
    try {
      groups = await invoke<DupGroup[]>("cleanup_duplicates");
      selected = new Set();
    } catch (e) {
      toast(String(e), "error");
    }
    searching = false;
  }

  async function trash() {
    confirmTrash = false;
    try {
      const report = await invoke<TrashReport>("cleanup_trash", { ids: toTrash.map((t) => t.track.id) });
      toast(trashMessage(report), report.errors.length ? "error" : "success", report.errors.length ? 10000 : undefined);
      await findDupes();
    } catch (e) {
      toast(String(e), "error");
    }
  }

  // Rows carry `data-clean-id`; a text field keeps its own menu (copy, paste).
  function find(target: HTMLElement): MenuEntry | null {
    const id = Number(target.closest<HTMLElement>("[data-clean-id]")?.dataset.cleanId);
    const all: Track[] = [...(titles?.rows ?? []).map((r) => r.track), ...(groups ?? []).flatMap((g) => g.tracks.map((t) => t.track))];
    const track = all.find((t) => t.id === id);
    return track ? { item: toItem(track), track, play: () => playItems([toItem(track)]) } : null;
  }

  // Corrected elsewhere (the track menu's « Modifier les informations »): the lists on screen follow.
  let seen = libState.version;
  $effect(() => {
    if (libState.version === seen) return;
    seen = libState.version;
    if (titles) scanTitles();
  });
</script>

<TrackMenu {find}>
  <div class="block">
    <h2>Titres génériques</h2>
    <p class="dim small">
      Repère les morceaux affichés « AUD », « Track 01 », « Sans titre »… Si le fichier contient un vrai titre dans ses informations intégrées, il vous est proposé ;
      sinon c'est à vous de l'écrire : Myvibes n'invente jamais un titre. Seule la bibliothèque Myvibes est corrigée, les fichiers gardent leur nom et leur contenu.
    </p>
    <div class="row">
      <Button id="cleanup-titles" onclick={scanTitles}><Search size={16} /> Repérer les titres génériques</Button>
      {#if undoable > 0}
        <Button variant="ghost" onclick={() => (confirmUndo = true)}><Undo2 size={14} /> Annuler les corrections ({undoable})</Button>
      {/if}
    </div>
    {#if titles && titles.rows.length === 0}
      <p role="status">Aucun titre générique dans la bibliothèque.</p>
    {:else if titles}
      <p class="small" role="status">{titles.rows.length} morceau(x) à vérifier. Aperçu : rien n'est modifié avant « Appliquer ».</p>
      <ul class="rows" aria-label="Titres génériques et corrections proposées">
        {#each titles.rows as r (r.track.id)}
          {@const id = r.track.id}
          <li data-clean-id={id}>
            {#if r.proposal}
              <label class="pick">
                <input type="checkbox" checked={checked.has(id)} onchange={() => (checked = toggle(checked, id))} />
                <span class="was">{r.track.title || "(vide)"}</span>
                <ArrowRight size={14} aria-label="devient" />
                <strong>{r.proposal.title}</strong>
              </label>
              <span class="dim small">Lu dans le fichier : {r.proposal.artist} · {r.proposal.album}</span>
            {:else}
              <div class="pick">
                <span class="was">{r.track.title || "(vide)"}</span>
                <ArrowRight size={14} aria-label="devient" />
                <input
                  type="text"
                  placeholder="Titre à saisir"
                  aria-label="Nouveau titre pour {fileName(r.track.path)}"
                  value={typed[id] ?? ""}
                  oninput={(e) => (typed[id] = e.currentTarget.value)}
                  oncontextmenu={(e) => e.stopPropagation()}
                />
              </div>
              <span class="dim small">Pas de titre fiable dans le fichier : à corriger à la main, ou à laisser tel quel.</span>
            {/if}
            <span class="dim small path">{r.track.artist} · {r.track.path}</span>
          </li>
        {/each}
      </ul>
      <div class="row">
        <Button variant="primary" disabled={!requests.length} onclick={applyTitles}>Appliquer {requests.length} correction(s)</Button>
      </div>
    {/if}
  </div>

  <div class="block">
    <h3>Doublons</h3>
    <p class="dim small">
      Compare les morceaux de même artiste et de même titre (durées à moins de 2 secondes) et le contenu des fichiers de même taille.
      « Copie identique » : les fichiers sont les mêmes, octet pour octet. « Version différente » : même morceau, autre fichier (format, qualité ou durée).
      Rien n'est coché ni supprimé pour vous.
    </p>
    <div class="row">
      <Button id="cleanup-dupes" disabled={searching} onclick={findDupes}><Copy size={16} /> {searching ? "Recherche en cours…" : "Rechercher les doublons"}</Button>
    </div>
    {#if searching}
      <p class="small" role="status">{progress[1] ? `Lecture des fichiers : ${progress[0]} sur ${progress[1]}` : "Comparaison de la bibliothèque…"}</p>
    {:else if groups && groups.length === 0}
      <p role="status">Aucun doublon trouvé.</p>
    {:else if groups}
      <p class="small" role="status">{groups.length} groupe(s). Cochez les fichiers à envoyer à la corbeille Windows ; il en reste toujours un par groupe.</p>
      <ul class="rows" aria-label="Groupes de doublons">
        {#each groups as g (g.tracks[0].track.id)}
          <li>
            <div class="pick"><strong>{g.tracks[0].track.artist} — {g.tracks[0].track.title}</strong> <span class="tag">{groupLabel(g)}</span></div>
            {#each g.tracks as t (t.track.id)}
              {@const id = t.track.id}
              {@const free = canCheck(g, selected, id)}
              <label class="file" data-clean-id={id} title={free ? undefined : "Il doit rester au moins un fichier de ce groupe"}>
                <input type="checkbox" checked={selected.has(id)} disabled={!free} onchange={() => (selected = toggle(selected, id))} />
                <span>
                  <span class="tag" class:same={t.copy !== null}>{copyLabel(t)}{t.copy !== null && g.tracks.some((x) => x.copy !== null && x.copy !== t.copy) ? ` ${t.copy + 1}` : ""}</span>
                  {t.track.title} · {formatTime(t.track.duration)} · {quality(t.track).codec} · {formatBytes(t.size)}
                  <span class="dim small path">{t.track.path}</span>
                </span>
              </label>
            {/each}
          </li>
        {/each}
      </ul>
      <div class="row">
        <Button variant="danger" disabled={!toTrash.length} onclick={() => (confirmTrash = true)}><Trash2 size={16} /> Envoyer {toTrash.length} fichier(s) à la corbeille</Button>
      </div>
    {/if}
  </div>
</TrackMenu>

<Modal bind:open={confirmUndo} title="Annuler les corrections ?" description="Les {undoable} morceau(x) corrigés par le nettoyage retrouvent le titre, l'artiste et l'album qu'ils avaient avant. Les fichiers ne sont pas concernés.">
  <div class="row end">
    <Button variant="ghost" onclick={() => (confirmUndo = false)}>Garder les corrections</Button>
    <Button variant="danger" onclick={undoTitles}>Annuler les corrections</Button>
  </div>
</Modal>

<Modal bind:open={confirmTrash} title="Envoyer à la corbeille Windows ?" description="Ces fichiers quittent leur dossier. Vous pouvez les restaurer depuis la corbeille de Windows, puis lancer « Analyser maintenant » : playlists, favoris et historique les retrouvent." width={640}>
  <ul class="rows">
    {#each toTrash as t (t.track.id)}
      <li class="small path">{t.track.path} · {formatBytes(t.size)}</li>
    {/each}
  </ul>
  <div class="row end">
    <Button variant="ghost" onclick={() => (confirmTrash = false)}>Ne rien supprimer</Button>
    <Button variant="danger" onclick={trash}>Envoyer à la corbeille</Button>
  </div>
</Modal>

<style>
  .block { display: flex; flex-direction: column; gap: var(--space-2); }
  .block p { margin: 0; }
  h2, h3 { font-size: calc(var(--font-size-base) * 16 / 14); margin-bottom: var(--space-1); }
  .row { display: flex; gap: var(--space-2); flex-wrap: wrap; }
  .end { justify-content: flex-end; }
  .small { font-size: calc(var(--font-size-base) * 12 / 14); }
  .rows { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-1); }
  .rows > li { display: flex; flex-direction: column; gap: var(--space-1); padding: var(--space-2) var(--space-3); background: var(--surface-2); border-radius: var(--radius-s); }
  .pick { display: flex; align-items: center; gap: var(--space-2); flex-wrap: wrap; min-height: var(--hit); }
  .pick input[type="text"] { flex: 1; min-width: calc(var(--font-size-base) * 10); }
  .was { text-decoration: line-through; color: var(--c-text-dim); }
  .file { display: flex; align-items: flex-start; gap: var(--space-2); min-height: var(--hit); padding-top: var(--space-1); }
  .path { display: block; word-break: break-all; user-select: text; }
  .tag { padding: 0 var(--space-2); border: 1px solid var(--c-border); border-radius: var(--radius-s); font-size: calc(var(--font-size-base) * 12 / 14); white-space: nowrap; }
  .tag.same { border-color: var(--c-accent); }
</style>
