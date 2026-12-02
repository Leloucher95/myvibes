<script lang="ts">
  import { onMount } from "svelte";
  import { Check, Copy, Download, Search, Trash2 } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import IconButton from "./ui/IconButton.svelte";
  import { setSetting } from "./api";
  import { currentLook } from "./appearance.svelte";
  import { CATEGORIES, creditLine, inCategory, localId, posterOf, sizeLine, type RemoteScene } from "./sceneLib";
  import { sceneState, setScene, refreshScenes, scenesApi, downloadScene } from "./scene.svelte";
  import { toast } from "./toast.svelte";

  let catalog = $state<RemoteScene[]>([]);
  let category = $state<string | null>(null);
  let announce = $state(""); // read by screen readers when a download ends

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
  const themeCat = $derived(CATEGORIES.find((c) => c.id === currentLook().scene));
  const credited = $derived(sceneState.scenes.filter((s) => s.credit));
  const progress = $derived(sceneState.downloads);
  const isCurrent = (r: RemoteScene) => sceneState.choice.kind === "file" && sceneState.choice.sceneId === localId(r.id);
  // From the list of local scenes itself: a scene deleted anywhere is offered for download again.
  const installed = (r: RemoteScene) => sceneState.scenes.some((s) => s.id === localId(r.id));
  const PER_PAGE = 24;

  async function readKey() {
    [keySet, keyHint] = await scenesApi.keyStatus();
  }

  onMount(() => {
    scenesApi.catalog().then((c) => (catalog = c)).catch((e) => toast(String(e), "error"));
    readKey();
  });

  /** Runs an action; a failure is shown instead of being lost. */
  async function guard(what: string, action: () => Promise<void>) {
    try {
      await action();
    } catch (e) {
      toast(`${what} : ${e}`, "error");
    }
  }

  async function download(r: RemoteScene) {
    announce = "";
    await guard(`« ${r.name} » n'a pas pu être téléchargée`, async () => {
      await downloadScene(r.id);
      announce = `« ${r.name} » est téléchargée et sert d'arrière-plan.`;
    });
  }

  const remove = (r: RemoteScene) =>
    guard(`« ${r.name} » n'a pas pu être supprimée`, async () => {
      // Only the copy Myvibes downloaded; if it is on screen, the theme's background comes back.
      if (isCurrent(r)) await setScene({ kind: "theme" });
      await scenesApi.remove(localId(r.id));
      await refreshScenes();
    });

  function saveKey(e: SubmitEvent) {
    e.preventDefault();
    if (!keyInput.trim()) return;
    guard("La clé n'a pas pu être enregistrée", async () => {
      await setSetting("scenes.pixabayKey", keyInput.trim());
      keyInput = "";
      await readKey();
    });
  }

  const clearKey = () =>
    guard("La clé n'a pas pu être effacée", async () => {
      await setSetting("scenes.pixabayKey", "");
      hits = [];
      searched = "";
      await readKey();
    });

  let searchLang: "fr" | "en" = "fr";
  async function search(words: string, more = false, lang: "fr" | "en" = searchLang) {
    if (!words.trim()) return;
    searching = true;
    searchError = "";
    try {
      const next = more ? page + 1 : 1;
      const r = await scenesApi.search(words, next, lang);
      searchLang = lang;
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

  const copy = (url: string) =>
    guard("L'adresse n'a pas pu être copiée", async () => {
      await navigator.clipboard.writeText(url);
      toast("Adresse de la page source copiée.", "success");
    });
</script>

{#snippet card(r: RemoteScene)}
  {@const poster = posterOf(r)}
  <li class="card" class:current={isCurrent(r)}>
    <div class="poster">
      {#if poster}<img src={poster} alt="" loading="lazy" decoding="async" />{/if}
    </div>
    <div class="meta">
      <span class="name ellipsis" title={r.name}>{r.name}</span>
      <span class="dim small credit">{creditLine(r)}</span>
      <span class="dim small">{sizeLine(r)}</span>
    </div>
    <div class="acts">
      {#if r.id in progress}
        <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(progress[r.id] * 100)} aria-label="Téléchargement de {r.name}">
          <span style:width="{progress[r.id] * 100}%"></span>
        </div>
      {:else if installed(r)}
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
  <h2>Bibliothèque de scènes</h2>
  <p class="dim">Des vidéos sous licence libre, vérifiées une à une (auteur et licence indiqués sur chaque carte). Rien n'est téléchargé d'avance : une scène n'arrive sur cet ordinateur que lorsque vous la choisissez.</p>

  <div class="cats" role="group" aria-label="Catégories de scènes">
    <button class="cat" aria-pressed={category === null} onclick={() => (category = null)}>Toutes</button>
    {#each CATEGORIES as c (c.id)}
      <button class="cat" aria-pressed={category === c.id} onclick={() => (category = c.id)}>{c.label}</button>
    {/each}
  </div>
  {#if themeCat && category !== themeCat.id}
    <p class="dim small">Dans l'esprit du thème actuel : <button class="link" onclick={() => (category = themeCat.id)}>{themeCat.label}</button></p>
  {/if}

  {#if shown.length}
    <ul class="cards">
      {#each shown as r (r.id)}{@render card(r)}{/each}
    </ul>
  {:else if catalog.length}
    <p class="dim">Pas encore de scène vérifiée dans « {label} ».{keySet ? "" : " Avec une clé Pixabay (ci-dessous), vous pouvez en chercher."}</p>
  {/if}

  <h3>Chercher sur Pixabay <span class="dim small">(facultatif)</span></h3>
  {#if keySet}
    <form class="row" onsubmit={(e) => { e.preventDefault(); search(query, false, "fr"); }}>
      <input type="search" bind:value={query} placeholder="Mots-clés, par exemple : forêt brume" aria-label="Mots-clés à chercher sur Pixabay" maxlength="100" />
      <Button type="submit" disabled={searching || !query.trim()}><Search size={14} /> Chercher</Button>
      {#if category}
        {@const c = CATEGORIES.find((x) => x.id === category)!}
        <Button type="button" variant="ghost" disabled={searching} onclick={() => search(c.query, false, "en")}>Chercher « {c.label} »</Button>
      {/if}
    </form>
    <p class="dim small">Clé enregistrée{keyHint ? ` (se termine par ${keyHint})` : ""}. <button class="link" onclick={clearKey}>Effacer la clé</button></p>
    {#if searching}<p class="dim" role="status">Recherche…</p>{/if}
    {#if searchError}<p class="err" role="alert">{searchError}</p>{/if}
    {#if searched}
      <p class="small">Vidéos fournies par Pixabay (pixabay.com), sous la licence de contenu Pixabay — {total} résultat{total > 1 ? "s" : ""} pour « {searched} ».</p>
      {#if hits.length}
        <ul class="cards">
          {#each hits as r (r.id)}{@render card(r)}{/each}
        </ul>
        {#if page * PER_PAGE < total && page < 20}
          <div><Button variant="ghost" disabled={searching} onclick={() => search(searched, true)}>Plus de résultats</Button></div>
        {/if}
      {:else if !searching && !searchError}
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

  <p class="sr-only" role="status">{announce}</p>

  {#if credited.length}
    <h3>Sources des scènes téléchargées</h3>
    <ul class="credits small">
      {#each credited as s (s.id)}
        <li>
          <b>{s.name}</b> — {creditLine(s.credit)}
          {#if s.credit?.licenseUrl}<br /><span class="dim">Licence : {s.credit.licenseUrl}</span>{/if}
          {#if s.credit?.pageUrl}<br /><span class="dim">Page source : {s.credit.pageUrl}</span>{/if}
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .lib { display: flex; flex-direction: column; gap: var(--space-2); }
  .lib p { margin: 0; }
  h2 { font-size: calc(var(--font-size-base) * 16 / 14); }
  h3 { font-size: var(--font-size-base); margin: var(--space-3) 0 0; }
  .small { font-size: calc(var(--font-size-base) * 12 / 14); }
  .err { color: var(--on-glass-danger); }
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
  .using { display: inline-flex; align-items: center; gap: var(--space-1); margin-right: auto; color: var(--on-glass-accent); font-weight: 600; }
  .credit { overflow-wrap: anywhere; }
  .bar { flex: 1; height: 6px; border-radius: var(--radius-s); background: var(--c-border); overflow: hidden; }
  .bar span { display: block; height: 100%; background: var(--c-accent); transition: width var(--dur-fast) linear; }
  .row { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2); }
  .row input { flex: 1 1 240px; max-width: 420px; }
  .link { border: 0; background: none; color: var(--on-glass-accent); cursor: pointer; padding: 0; text-decoration: underline; font: inherit; }
  .credits { margin: 0; padding-left: var(--space-4); display: flex; flex-direction: column; gap: var(--space-1); user-select: text; overflow-wrap: anywhere; }
</style>
