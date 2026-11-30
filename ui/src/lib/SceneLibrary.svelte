<script lang="ts">
  import { onMount } from "svelte";
  import { Check, Copy, Download, Search, Trash2 } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import IconButton from "./ui/IconButton.svelte";
  import { on, setSetting } from "./api";
  import { CATEGORIES, creditLine, inCategory, localId, posterOf, sizeLine, type RemoteScene } from "./sceneLib";
  import { sceneState, setScene, refreshScenes, scenesApi } from "./scene.svelte";
  import { toast } from "./toast.svelte";

  let catalog = $state<RemoteScene[]>([]);
  let category = $state<string | null>(null);
  let progress = $state<Record<string, number>>({}); // remote id → 0..1 while it downloads

  let keySet = $state(false);
  let keyHint = $state("");
  let keyInput = $state("");
  let query = $state("");
  let hits = $state<RemoteScene[]>([]);
  let total = $state(0);
  let page = $state(1);
  let searched = $state("");
  let searching = $state(false);
  let searchError = $state("");

  const shown = $derived(inCategory(catalog, category));
  const label = $derived(CATEGORIES.find((c) => c.id === category)?.label ?? "");
  const credited = $derived(sceneState.scenes.filter((s) => s.credit));
  const isCurrent = (r: RemoteScene) => sceneState.choice.kind === "file" && sceneState.choice.sceneId === localId(r.id);

  async function readKey() {
    [keySet, keyHint] = await scenesApi.keyStatus();
  }

  onMount(() => {
    scenesApi.catalog().then((c) => (catalog = c)).catch((e) => toast(String(e), "error"));
    readKey();
    const un = on<{ id: string; done: number; total: number }>("scenes://progress", (p) => {
      if (p.id in progress) progress[p.id] = p.total > 0 ? p.done / p.total : 0;
    });
    return () => un.then((f) => f());
  });

  const mark = (id: string, installed: boolean) => {
    for (const list of [catalog, hits]) for (const s of list) if (s.id === id) s.installed = installed;
  };

  async function download(r: RemoteScene) {
    progress[r.id] = 0;
    try {
      const s = await scenesApi.download(r.id);
      mark(r.id, true);
      await refreshScenes();
      await setScene({ kind: "file", sceneId: s.id });
    } catch (e) {
      toast(`« ${r.name} » n'a pas pu être téléchargée : ${e}`, "error");
    } finally {
      delete progress[r.id];
    }
  }

  async function remove(r: RemoteScene) {
    // Only the copy Myvibes downloaded; if it is on screen, the theme's background comes back.
    if (isCurrent(r)) await setScene({ kind: "theme" });
    await scenesApi.remove(localId(r.id));
    mark(r.id, false);
    await refreshScenes();
  }

  async function saveKey(e: SubmitEvent) {
    e.preventDefault();
    if (!keyInput.trim()) return;
    await setSetting("scenes.pixabayKey", keyInput.trim());
    keyInput = "";
    await readKey();
  }

  async function clearKey() {
    await setSetting("scenes.pixabayKey", "");
    hits = [];
    searched = "";
    await readKey();
  }

  async function search(words: string, more = false) {
    if (!words.trim()) return;
    searching = true;
    searchError = "";
    try {
      const next = more ? page + 1 : 1;
      const r = await scenesApi.search(words, next);
      hits = more ? [...hits, ...r.scenes.filter((s) => !hits.some((h) => h.id === s.id))] : r.scenes;
      total = r.total;
      page = next;
      searched = words;
    } catch (e) {
      searchError = String(e);
    } finally {
      searching = false;
    }
  }

  async function copy(url: string) {
    await navigator.clipboard.writeText(url);
    toast("Adresse de la page source copiée.", "success");
  }
</script>

{#snippet card(r: RemoteScene)}
  {@const poster = posterOf(r)}
  <li class="card" class:current={isCurrent(r)}>
    <div class="poster">
      {#if poster}<img src={poster} alt="" loading="lazy" decoding="async" />{/if}
    </div>
    <div class="meta">
      <span class="name ellipsis" title={r.name}>{r.name}</span>
      <span class="dim small ellipsis" title={creditLine(r)}>{creditLine(r)}</span>
      <span class="dim small">{sizeLine(r)}</span>
    </div>
    <div class="acts">
      {#if r.id in progress}
        <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(progress[r.id] * 100)} aria-label="Téléchargement de {r.name}">
          <span style:width="{progress[r.id] * 100}%"></span>
        </div>
      {:else if r.installed}
        {#if isCurrent(r)}
          <span class="small using"><Check size={14} aria-hidden="true" /> Utilisée</span>
        {:else}
          <Button onclick={() => setScene({ kind: "file", sceneId: localId(r.id) })}>Utiliser</Button>
        {/if}
        <IconButton size="s" label="Supprimer {r.name} de cet ordinateur" onclick={() => remove(r)}><Trash2 size={14} /></IconButton>
      {:else}
        <Button onclick={() => download(r)}><Download size={14} /> Télécharger et utiliser</Button>
      {/if}
      <IconButton size="s" label="Copier l'adresse de la page source de {r.name}" onclick={() => copy(r.pageUrl)}><Copy size={14} /></IconButton>
    </div>
  </li>
{/snippet}

<div class="lib">
  <h3>Bibliothèque de scènes</h3>
  <p class="dim">Des vidéos libres de droits, vérifiées une à une. Rien n'est téléchargé d'avance : une scène n'arrive sur cet ordinateur que lorsque vous la choisissez.</p>

  <div class="cats" role="group" aria-label="Catégories de scènes">
    <button class="cat" aria-pressed={category === null} onclick={() => (category = null)}>Toutes</button>
    {#each CATEGORIES as c (c.id)}
      <button class="cat" aria-pressed={category === c.id} onclick={() => (category = c.id)}>{c.label}</button>
    {/each}
  </div>

  {#if shown.length}
    <ul class="cards">
      {#each shown as r (r.id)}{@render card(r)}{/each}
    </ul>
  {:else if catalog.length}
    <p class="dim">Pas encore de scène vérifiée dans « {label} ».{keySet ? "" : " Avec une clé Pixabay (ci-dessous), vous pouvez en chercher."}</p>
  {/if}

  <h3>Chercher sur Pixabay <span class="dim small">(facultatif)</span></h3>
  {#if keySet}
    <form class="row" onsubmit={(e) => { e.preventDefault(); search(query); }}>
      <input type="search" bind:value={query} placeholder="Mots-clés, par exemple : forêt brume" aria-label="Mots-clés à chercher sur Pixabay" maxlength="100" />
      <Button type="submit" disabled={searching || !query.trim()}><Search size={14} /> Chercher</Button>
      {#if category}
        {@const c = CATEGORIES.find((x) => x.id === category)!}
        <Button type="button" variant="ghost" disabled={searching} onclick={() => search(c.query)}>Chercher « {c.label} »</Button>
      {/if}
    </form>
    <p class="dim small">Clé enregistrée{keyHint ? ` (se termine par ${keyHint})` : ""}. <button class="link" onclick={clearKey}>Effacer la clé</button></p>
    {#if searching}<p class="dim" role="status">Recherche…</p>{/if}
    {#if searchError}<p class="err" role="alert">{searchError}</p>{/if}
    {#if searched && !searching && !searchError}
      <p class="small">Vidéos fournies par Pixabay (pixabay.com), sous la licence de contenu Pixabay — {total} résultat{total > 1 ? "s" : ""} pour « {searched} ».</p>
      {#if hits.length}
        <ul class="cards">
          {#each hits as r (r.id)}{@render card(r)}{/each}
        </ul>
        {#if hits.length < total && page < 20}
          <div><Button variant="ghost" disabled={searching} onclick={() => search(searched, true)}>Plus de résultats</Button></div>
        {/if}
      {:else}
        <p class="dim">Aucune vidéo utilisable pour cette recherche.</p>
      {/if}
    {/if}
  {:else}
    <p class="dim">Pixabay propose des milliers de vidéos gratuites. Pour y chercher depuis Myvibes, il faut votre propre clé, gratuite : créez un compte sur pixabay.com, puis copiez la clé affichée sur pixabay.com/api/docs. Elle reste sur cet ordinateur et n'est envoyée qu'à Pixabay.</p>
    <form class="row" onsubmit={saveKey}>
      <input type="password" bind:value={keyInput} placeholder="Clé Pixabay" aria-label="Clé Pixabay" autocomplete="off" />
      <Button type="submit" disabled={!keyInput.trim()}>Enregistrer la clé</Button>
    </form>
  {/if}

  {#if credited.length}
    <h3>Sources des scènes téléchargées</h3>
    <ul class="credits small">
      {#each credited as s (s.id)}
        <li><b>{s.name}</b> — {creditLine(s.credit)}</li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .lib { display: flex; flex-direction: column; gap: var(--space-2); }
  .lib p { margin: 0; }
  h3 { font-size: var(--font-size-base); margin: var(--space-3) 0 0; }
  .small { font-size: calc(var(--font-size-base) * 12 / 14); }
  .err { color: var(--c-danger); }
  .cats { display: flex; flex-wrap: wrap; gap: var(--space-1); }
  .cat {
    min-height: 28px;
    padding: 0 var(--space-3);
    border: 1px solid var(--c-border);
    border-radius: var(--radius-l);
    background: transparent;
    color: var(--c-text-dim);
    font: inherit;
    font-size: calc(var(--font-size-base) * 12 / 14);
    cursor: pointer;
    transition: color var(--dur-fast), border-color var(--dur-fast), background var(--dur-fast);
  }
  .cat:hover { color: var(--c-text); }
  .cat[aria-pressed="true"] { background: var(--c-accent); border-color: var(--c-accent); color: var(--c-accent-text); font-weight: 600; }
  .cards { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: var(--space-3); }
  .card { display: flex; flex-direction: column; min-width: 0; border: 1px solid var(--c-border); border-radius: var(--radius-m); background: var(--surface-2); box-shadow: var(--edge); overflow: hidden; }
  .card.current { border-color: var(--c-accent); }
  .poster { aspect-ratio: 16 / 9; background: var(--c-bg); }
  .poster img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .meta { display: flex; flex-direction: column; gap: 2px; padding: var(--space-2) var(--space-3) 0; min-width: 0; }
  .name { font-weight: 600; }
  .acts { display: flex; align-items: center; gap: var(--space-1); padding: var(--space-2) var(--space-3) var(--space-3); min-height: calc(var(--hit) + var(--space-2) + var(--space-3)); }
  .acts :global(.btn) { margin-right: auto; }
  .using { display: inline-flex; align-items: center; gap: var(--space-1); margin-right: auto; color: var(--c-accent); font-weight: 600; }
  .bar { flex: 1; height: 6px; border-radius: 3px; background: var(--c-border); overflow: hidden; }
  .bar span { display: block; height: 100%; background: var(--c-accent); transition: width var(--dur-fast) linear; }
  .row { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2); }
  .row input { flex: 1 1 240px; max-width: 420px; }
  .link { border: 0; background: none; color: var(--c-accent); cursor: pointer; padding: 0; text-decoration: underline; font: inherit; }
  .credits { margin: 0; padding-left: var(--space-4); display: flex; flex-direction: column; gap: 2px; user-select: text; }
</style>
