<script lang="ts">
  import { tick } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { DropdownMenu } from "bits-ui";
  import {
    AudioWaveform, ChevronsRight, CircleHelp, Download, Film, FolderPlus, Image, Info, Library, Palette, RefreshCw, Search, SlidersHorizontal, Trash2,
    TriangleAlert, Type,
  } from "@lucide/svelte";
  import Button from "../ui/Button.svelte";
  import IconButton from "../ui/IconButton.svelte";
  import Modal from "../ui/Modal.svelte";
  import DownloadSettings from "../DownloadSettings.svelte";
  import AppearanceSettings from "../AppearanceSettings.svelte";
  import BackgroundSettings from "../BackgroundSettings.svelte";
  import SceneLibrary from "../SceneLibrary.svelte";
  import AudioSettings from "../AudioSettings.svelte";
  import NormalizeSettings from "../NormalizeSettings.svelte";
  import EnrichSettings from "../EnrichSettings.svelte";
  import VisualizerSettings from "../VisualizerSettings.svelte";
  import TypographySettings from "../TypographySettings.svelte";
  import Select from "../ui/Select.svelte";
  import { help, setHelpLevel } from "../help/store.svelte";
  import { LEVELS, type HelpLevel } from "../help/texts";
  import { lib, libState, type Folder, type Track } from "../library.svelte";
  import { appInfo, type AppInfo } from "../api";
  import { formatTime, timeAgo } from "../format";
  import { toast } from "../toast.svelte";
  import { upd, checkUpdates, installUpdate } from "../updates.svelte";
  import { nav, openSettings } from "../nav.svelte";
  import { typo } from "../typo.svelte";
  import { TABS, fitCount, moveFocus, searchSettings, shownTabs, type SettingsTab } from "../settingsNav";

  const ICONS = {
    appearance: Palette, background: Image, scenes: Film, typography: Type, audio: SlidersHorizontal,
    visualizer: AudioWaveform, library: Library, downloads: Download, help: CircleHelp, about: Info,
  } satisfies Record<SettingsTab, unknown>;
  const MORE_WIDTH = 48;

  let folders = $state<Folder[]>([]);
  let info = $state<AppInfo | null>(null);
  let dupes = $state<Track[][] | null>(null);
  let dupesOpen = $state(false);
  let removing = $state<Folder | null>(null);

  let query = $state("");
  let rowWidth = $state(0);
  let tabWidth = $state(0);
  let listEl = $state<HTMLElement | null>(null);
  let scrollEl = $state<HTMLElement | null>(null);

  const tab = $derived(nav.settingsTab);
  const shown = $derived(shownTabs(tab, fitCount(rowWidth, tabWidth, MORE_WIDTH, TABS.length)));
  const hidden = $derived(TABS.filter((t) => !shown.some((s) => s.id === t.id)));
  const results = $derived(query.trim() ? searchSettings(query) : null);
  const tabLabel = (id: SettingsTab) => TABS.find((t) => t.id === id)!.label;

  $effect(() => {
    void libState.version;
    lib.folders().then((f) => (folders = f));
  });
  appInfo().then((i) => (info = i));

  // Tabs all have the same width (it follows the text size): one measure is enough.
  $effect(() => {
    void rowWidth;
    void typo.settings.size;
    const first = listEl?.querySelector<HTMLElement>("[role=tab]");
    if (first) tabWidth = first.offsetWidth;
  });

  const select = (id: SettingsTab) => openSettings(id);

  // Each screen opens at its top and without a pending search, however it was reached (tab, menu,
  // search result, command palette), even when it is the one already open.
  $effect(() => {
    void nav.settingsVisit;
    query = "";
    if (scrollEl) scrollEl.scrollTop = 0;
  });

  const focusTab = (id: SettingsTab) => tick().then(() => document.getElementById(`settab-${id}`)?.focus());

  // One stop in the Tab order for the whole row: arrows move between the tabs and the overflow button.
  function onKey(e: KeyboardEvent, index: number) {
    const next = moveFocus(index, e, shown.length + (hidden.length ? 1 : 0));
    if (next === null) return;
    e.preventDefault();
    if (next < shown.length) {
      select(shown[next].id);
      focusTab(shown[next].id);
    } else document.getElementById("settab-more")?.focus();
  }

  // A search result opens its screen, then shows the control it names.
  $effect(() => {
    const target = nav.settingsTarget;
    if (!target) return;
    nav.settingsTarget = null;
    tick().then(() =>
      requestAnimationFrame(() => {
        const el = document.getElementById(target);
        if (!el) return;
        el.scrollIntoView({ block: "center" });
        el.focus();
        // Shown until the next click or key: it must not depend on animations being allowed.
        el.classList.add("found");
        const clear = () => el.classList.remove("found");
        for (const type of ["pointerdown", "keydown"]) addEventListener(type, clear, { once: true, capture: true });
      }),
    );
  });

  function openResult(e: { tab: SettingsTab; target?: string }) {
    openSettings(e.tab, e.target ?? null);
    if (!e.target) focusTab(e.tab);
  }

  async function addFolder() {
    const dir = await open({ directory: true, title: "Choisir un dossier de musique" });
    if (typeof dir !== "string") return;
    try {
      await lib.addFolder(dir);
      folders = await lib.folders();
    } catch (e) {
      toast(String(e), "error");
    }
  }

  async function confirmRemove() {
    if (!removing) return;
    await lib.removeFolder(removing.id);
    removing = null;
    folders = await lib.folders();
  }

  async function findDupes() {
    dupes = await lib.duplicates();
    dupesOpen = true;
  }
</script>

<section class="settings">
  <header class="band">
    <div class="top">
      <h1>Réglages</h1>
      <label class="search">
        <Search size={16} aria-hidden="true" />
        <input type="search" bind:value={query} placeholder="Chercher un réglage" aria-label="Chercher dans tous les réglages" onkeydown={(e) => e.key === "Escape" && (query = "")} />
      </label>
    </div>
    <div class="tabrow" bind:clientWidth={rowWidth}>
      <div class="tablist" role="tablist" aria-label="Catégories de réglages" bind:this={listEl}>
        {#each shown as t, i (t.id)}
          {@const Icon = ICONS[t.id]}
          <button class="tab" role="tab" id="settab-{t.id}" aria-selected={t.id === tab} aria-controls={results ? undefined : "setpanel"} tabindex={t.id === tab ? 0 : -1} onclick={() => select(t.id)} onkeydown={(e) => onKey(e, i)}>
            <Icon size={20} aria-hidden="true" />
            <span class="ellipsis">{t.label}</span>
          </button>
        {/each}
      </div>
      {#if hidden.length}
        <DropdownMenu.Root>
          <DropdownMenu.Trigger id="settab-more" class="more" tabindex={-1} aria-label="Autres catégories ({hidden.length})" title="Autres catégories" onkeydown={(e) => onKey(e, shown.length)}>
            <ChevronsRight size={18} aria-hidden="true" />
          </DropdownMenu.Trigger>
          <DropdownMenu.Portal>
            <DropdownMenu.Content class="menu" align="end" sideOffset={4} onCloseAutoFocus={(e) => { e.preventDefault(); focusTab(tab); }}>
              {#each hidden as t (t.id)}
                {@const Icon = ICONS[t.id]}
                <DropdownMenu.Item class="mi" onSelect={() => select(t.id)}><Icon size={16} aria-hidden="true" /> {t.label}</DropdownMenu.Item>
              {/each}
            </DropdownMenu.Content>
          </DropdownMenu.Portal>
        </DropdownMenu.Root>
      {/if}
    </div>
  </header>

  <div class="scroll" bind:this={scrollEl}>
    {#if results}
      <div class="col" role="region" aria-label="Résultats de la recherche">
        <p class="dim" role="status">{results.length ? `${results.length} réglage(s) trouvé(s)` : `Aucun réglage ne correspond à « ${query.trim()} ».`}</p>
        <ul class="results">
          {#each results as r (r.tab + r.label)}
            {@const Icon = ICONS[r.tab]}
            <li>
              <button class="result" onclick={() => openResult(r)}>
                <Icon size={16} aria-hidden="true" />
                <span class="rlabel">{r.label}</span>
                <span class="dim small">{tabLabel(r.tab)}</span>
              </button>
            </li>
          {/each}
        </ul>
      </div>
    {:else}
      <div class="col" class:wide={tab === "scenes"} role="tabpanel" id="setpanel" aria-labelledby="settab-{tab}">
        {#if tab === "appearance"}
          <AppearanceSettings />
        {:else if tab === "background"}
          <BackgroundSettings />
        {:else if tab === "scenes"}
          <SceneLibrary />
        {:else if tab === "typography"}
          <TypographySettings />
        {:else if tab === "audio"}
          <AudioSettings />
          <NormalizeSettings />
        {:else if tab === "visualizer"}
          <VisualizerSettings />
        {:else if tab === "library"}
          <div class="block">
            <h2>Dossiers de musique</h2>
            <p class="dim">Myvibes lit ces dossiers et leurs sous-dossiers. Vos fichiers ne sont jamais déplacés ni modifiés.</p>
            <ul class="folders">
              {#each folders as f (f.id)}
                <li>
                  {#if !f.exists}<TriangleAlert size={16} class="warn" aria-label="Dossier introuvable" />{/if}
                  <span class="path ellipsis" title={f.path}>{f.path}</span>
                  <span class="dim">{f.tracks} titre(s)</span>
                  <IconButton size="s" label="Retirer le dossier {f.path}" onclick={() => (removing = f)}><Trash2 size={14} /></IconButton>
                </li>
              {:else}
                <li class="dim">Aucun dossier.</li>
              {/each}
            </ul>
            <div class="row">
              <Button onclick={addFolder}><FolderPlus size={16} /> Ajouter un dossier</Button>
              <Button disabled={libState.scanning} onclick={() => lib.scan()}><RefreshCw size={16} /> {libState.scanning ? "Analyse en cours…" : "Analyser maintenant"}</Button>
              <Button variant="ghost" onclick={findDupes}>Rechercher les doublons</Button>
            </div>
          </div>
          <EnrichSettings />
        {:else if tab === "downloads"}
          <DownloadSettings />
        {:else if tab === "help"}
          <div class="block">
            <h2>Explications</h2>
            <p class="dim">L'icône d'information à côté d'un réglage ouvre son explication, au clic ou au survol.</p>
            <div class="field">
              <label for="help-level">Niveau des explications</label>
              <Select id="help-level" value={help.level} options={LEVELS.map((l) => ({ value: l.id, label: l.label }))} onchange={(v) => setHelpLevel(v as HelpLevel)} />
            </div>
          </div>
        {:else}
          <div class="block">
            <h2>À propos</h2>
            {#if info}
              <p class="dim">Myvibes {info.version} · édition {info.portable ? "portable" : "installée"}</p>
              <p class="dim small">Données : {info.dataDir}</p>
              {#if info.portable}
                <p class="dim small">Édition portable : mettez-la à jour en remplaçant son dossier (vos données dans <code>data\</code> restent).</p>
              {:else}
                <p class="dim small">
                  Mises à jour signées : chaque paquet est vérifié avec la clé publique de Myvibes avant installation.
                  {#if upd.checkedAt}Dernière vérification {timeAgo(upd.checkedAt)}.{/if}
                </p>
                {#if upd.available}
                  <div class="update" role="status">
                    <strong>Myvibes {upd.available.version} est disponible</strong>
                    {#if upd.available.notes}<p class="small notes">{upd.available.notes}</p>{/if}
                    {#if upd.installing}
                      <p class="dim small">Téléchargement… {upd.total ? `${Math.round((upd.done / upd.total) * 100)} %` : ""} — Myvibes redémarrera tout seul.</p>
                    {:else}
                      <div><Button variant="primary" onclick={installUpdate}>Installer et redémarrer</Button></div>
                    {/if}
                  </div>
                {/if}
                <div><Button disabled={upd.checking || upd.installing} onclick={() => checkUpdates(true)}><RefreshCw size={16} /> {upd.checking ? "Vérification…" : "Rechercher une mise à jour"}</Button></div>
              {/if}
            {/if}
          </div>
        {/if}
      </div>
    {/if}
  </div>
</section>

<Modal bind:open={dupesOpen} title="Doublons" description="Même artiste et même titre, durées à moins de 2 secondes. Rien n'est supprimé automatiquement." width={640}>
  {#if dupes && dupes.length === 0}
    <p>Aucun doublon trouvé.</p>
  {:else if dupes}
    <ul class="dupes">
      {#each dupes as g, i (i)}
        <li>
          <strong>{g[0].artist} — {g[0].title}</strong>
          {#each g as t (t.id)}
            <div class="dim small">{formatTime(t.duration)} · {t.codec ?? "?"} · {t.path}</div>
          {/each}
        </li>
      {/each}
    </ul>
  {/if}
</Modal>

<Modal open={removing !== null} title="Retirer ce dossier ?" description="Ses titres quittent la bibliothèque (et les playlists). Les fichiers restent sur le disque.">
  <p class="small">{removing?.path}</p>
  <div class="row end">
    <Button variant="ghost" onclick={() => (removing = null)}>Annuler</Button>
    <Button variant="danger" onclick={confirmRemove}>Retirer</Button>
  </div>
</Modal>

<style>
  /* The band stays in place; only the open screen scrolls. */
  .settings { height: 100%; display: flex; flex-direction: column; gap: var(--space-4); --tab-w: calc(var(--font-size-base) * 8); }
  .band { flex: none; display: flex; flex-direction: column; gap: var(--space-3); }
  .top { display: flex; align-items: center; justify-content: space-between; gap: var(--space-4); }
  h1 { font-size: calc(var(--font-size-base) * 28 / 14); }
  h2 { font-size: calc(var(--font-size-base) * 16 / 14); margin-bottom: var(--space-1); }
  .search { display: flex; align-items: center; gap: var(--space-2); flex: 0 1 calc(var(--font-size-base) * 20); color: var(--c-text-dim); }
  .search input { flex: 1; min-width: 0; }

  .tabrow { display: flex; align-items: stretch; justify-content: center; gap: var(--space-1); min-width: 0; }
  .tablist { display: flex; flex-direction: row; gap: 0; min-width: 0; }
  .tab {
    flex: none;
    width: var(--tab-w);
    min-height: calc(var(--hit) + var(--space-3));
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--space-1);
    padding: var(--space-1) var(--space-2);
    border: 0;
    border-radius: var(--radius-m);
    background: none;
    color: var(--c-text-dim);
    font: inherit;
    font-size: calc(var(--font-size-base) * 12 / 14);
    cursor: pointer;
    transition: background var(--dur-fast) ease-out, color var(--dur-fast) ease-out;
  }
  .tab span { max-width: 100%; }
  .tab:hover { color: var(--c-text); background: var(--surface-2); }
  .tab[aria-selected="true"] { color: var(--c-text); font-weight: 600; background: var(--surface-2); box-shadow: var(--edge); }
  .tab[aria-selected="true"] :global(svg) { color: var(--on-glass-accent); }
  .tabrow :global(.more) {
    flex: none;
    width: var(--hit);
    display: grid;
    place-items: center;
    border: 0;
    border-radius: var(--radius-m);
    background: none;
    color: var(--c-text-dim);
    cursor: pointer;
  }
  .tabrow :global(.more:hover), .tabrow :global(.more[data-state="open"]) { color: var(--c-text); background: var(--surface-2); }

  .scroll { flex: 1; min-height: 0; overflow: auto; padding-bottom: var(--space-5); }
  .col { width: 100%; max-width: 650px; margin: 0 auto; display: flex; flex-direction: column; gap: var(--space-4); --form-label: min(220px, 40%); }
  .col.wide { max-width: 1000px; }
  /* A thin line between the groups of a screen. */
  .settings .col :global(h3) { margin-top: var(--space-4); padding-top: var(--space-4); border-top: 1px solid var(--c-border); }
  .settings .col :global(.withhelp) { margin-top: var(--space-4); padding-top: var(--space-4); border-top: 1px solid var(--c-border); }
  .settings .col :global(.withhelp h3) { margin: 0; padding: 0; border: 0; }
  .scroll :global(.found) { outline: 2px solid var(--c-accent); outline-offset: 2px; }

  .results { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-1); }
  .result { width: 100%; display: flex; align-items: center; gap: var(--space-3); min-height: var(--hit); padding: var(--space-2) var(--space-3); border: 0; border-radius: var(--radius-s); background: none; color: var(--c-text); font: inherit; text-align: left; cursor: pointer; }
  .result:hover { background: var(--surface-2); }
  .rlabel { flex: 1; min-width: 0; }

  .block { display: flex; flex-direction: column; gap: var(--space-2); }
  .block p { margin: 0; }
  .field { display: grid; grid-template-columns: var(--form-label) minmax(0, 1fr); align-items: center; gap: var(--space-2) var(--space-4); }
  .field :global(.sel) { justify-self: start; }
  .folders { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-1); }
  .folders li { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2) var(--space-3); background: var(--surface-2); border-radius: var(--radius-s); }
  .folders :global(.warn) { color: var(--on-glass-warning); flex: none; }
  .path { flex: 1; min-width: 0; }
  .row { display: flex; gap: var(--space-2); flex-wrap: wrap; }
  .end { justify-content: flex-end; }
  .small { font-size: calc(var(--font-size-base) * 12 / 14); word-break: break-all; }
  .update { display: flex; flex-direction: column; gap: var(--space-2); padding: var(--space-3) var(--space-4); border: 1px solid var(--c-accent); border-radius: var(--radius-m); background: var(--surface-2); }
  .notes { white-space: pre-line; }
  .dupes { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-3); user-select: text; }
</style>
