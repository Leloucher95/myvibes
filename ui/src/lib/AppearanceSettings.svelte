<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { Copy, Pencil, Trash2, Upload, Download, Check, ImagePlus, RotateCcw } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import IconButton from "./ui/IconButton.svelte";
  import Select from "./ui/Select.svelte";
  import Help from "./ui/Help.svelte";
  import Modal from "./ui/Modal.svelte";
  import {
    look, themesApi, setTheme, setProfile, resetDegrade, applyTokens, contrastIssues, active, currentLook,
    PROFILES, DEGRADE_STEPS, type Theme, type ThemeEntry,
  } from "./appearance.svelte";
  import { toast } from "./toast.svelte";
  import { describeLook, resolveLook, UNIVERSE_LABEL } from "./universe";
  import ThemePreview from "./ThemePreview.svelte";
  import { followThemeLayout } from "./layout.svelte";
  import { imm, resetLayout, setLayoutTools } from "./immersive.svelte";
  import { setViz } from "./viz/store.svelte";

  const COLOR_KEYS: [string, string][] = [
    ["c-bg", "Fond"], ["c-surface", "Panneaux"], ["c-surface-2", "Panneaux (survol)"], ["c-border", "Bordures"],
    ["c-text", "Texte"], ["c-text-dim", "Texte secondaire"], ["c-accent", "Accent"], ["c-accent-text", "Texte sur l'accent"],
    ["c-focus", "Focus clavier"], ["c-danger", "Erreur"], ["c-success", "Succès"], ["c-warning", "Avertissement"],
  ];
  const FONTS = [
    "\"Segoe UI Variable Text\", \"Segoe UI\", system-ui, sans-serif",
    "Bahnschrift, \"Segoe UI\", sans-serif",
    "Georgia, \"Times New Roman\", serif",
    "Consolas, \"Courier New\", monospace",
    "\"Trebuchet MS\", sans-serif",
  ];
  const GENERATED = [["none", "Aucun"], ["aurora", "Aurore"], ["particles", "Particules"], ["waves", "Vagues"], ["grid", "Grille rétro"], ["stars", "Étoiles"]];

  let editing = $state<Theme | null>(null);
  let editingFrom = $state<ThemeEntry | null>(null);
  let confirmDelete = $state<ThemeEntry | null>(null);

  const base = $derived.by(() => {
    const cs = getComputedStyle(document.documentElement);
    return Object.fromEntries(COLOR_KEYS.map(([k]) => [k, cs.getPropertyValue(`--${k}`).trim()]));
  });
  const issues = $derived(editing ? contrastIssues(editing.tokens, base) : []);

  const num = (v: string | undefined, d: number) => (v === undefined ? d : parseFloat(v));

  function startEdit(t: ThemeEntry | null, duplicate: boolean) {
    const src = t ?? active();
    const copy: Theme = structuredClone({
      id: src?.id ?? "perso",
      name: src?.name ?? "Mon thème",
      version: 1,
      tokens: { ...(src?.tokens ?? {}) },
      background: { ...(src?.background ?? { type: "generated", src: "none" }) },
      look: { ...(src?.look ?? {}) }, // a copy keeps the universe of its model
    });
    if (duplicate || !t || t.builtin) {
      copy.id = `${copy.id}-perso-${Date.now().toString(36).slice(-4)}`;
      copy.name = `${copy.name} (perso)`;
    }
    editing = copy;
    editingFrom = src;
    look.previewing = true;
  }

  // Home layout, immersive zones and visualizer style go back to what each theme suggests.
  async function followTheme() {
    await Promise.all([followThemeLayout(), resetLayout(), setViz({ followTheme: true })]);
    toast("L'accueil, les zones du mode immersif et le visualiseur suivent de nouveau le thème.", "success");
  }

  // Live preview while editing; the saved theme comes back on cancel.
  $effect(() => {
    if (editing) applyTokens($state.snapshot(editing.tokens));
  });

  function cancel() {
    editing = null;
    look.previewing = false;
    applyTokens(active()?.tokens ?? {});
  }

  async function save() {
    if (!editing) return;
    try {
      const from = editingFrom?.backgroundPath ? editingFrom.backgroundPath.replace(/[\\/][^\\/]+$/, "") : null;
      const saved = await themesApi.save($state.snapshot(editing), from);
      look.themes = await themesApi.list();
      editing = null;
      look.previewing = false;
      await setTheme(saved.id);
      toast("Thème enregistré.", "success");
    } catch (e) {
      toast(String(e), "error");
    }
  }

  async function pickAsset(kind: "image" | "video") {
    if (!editing) return;
    const f = await open({ filters: [{ name: kind === "image" ? "Images" : "Vidéos", extensions: kind === "image" ? ["jpg", "jpeg", "png", "webp", "avif"] : ["mp4", "webm"] }] });
    if (typeof f !== "string") return;
    try {
      const name = await themesApi.addAsset(editing.id, f);
      editing.background = kind === "image" ? { type: "image", src: name, fallback: null } : { type: "video", src: name, fallback: editing.background.fallback ?? null };
      toast(kind === "video" ? "Vidéo ajoutée. Ajoutez aussi une image de secours (utilisée quand le PC est chargé)." : "Image ajoutée.", "success");
    } catch (e) {
      toast(String(e), "error");
    }
  }

  async function pickFallback() {
    if (!editing) return;
    const f = await open({ filters: [{ name: "Images", extensions: ["jpg", "jpeg", "png", "webp", "avif"] }] });
    if (typeof f !== "string") return;
    editing.background.fallback = await themesApi.addAsset(editing.id, f);
  }

  async function doImport() {
    const dir = await open({ directory: true, title: "Dossier du thème (contenant theme.json)" });
    if (typeof dir !== "string") return;
    try {
      const t = await themesApi.import(dir);
      look.themes = await themesApi.list();
      toast(`Thème « ${t.name} » importé.`, "success");
      // Colours with an alpha channel included: judged over what shows through them.
      const unreadable = contrastIssues(t.tokens, {}); // only the colours the theme sets itself
      if (unreadable.length) toast(`« ${t.name} » — ${unreadable[0]}${unreadable.length > 1 ? ` (et ${unreadable.length - 1} autre(s))` : ""}. Vous pouvez le corriger dans l'éditeur de thème.`, "error", 10000);
    } catch (e) {
      toast(String(e), "error");
    }
  }

  async function doExport(t: ThemeEntry) {
    const dir = await open({ directory: true, title: "Où exporter le thème" });
    if (typeof dir === "string") toast(`Exporté dans ${await themesApi.export(t.id, dir)}`, "success");
  }

  async function doDelete() {
    if (!confirmDelete) return;
    await themesApi.remove(confirmDelete.id);
    if (look.activeId === confirmDelete.id) await setTheme("live-wallpaper");
    look.themes = await themesApi.list();
    confirmDelete = null;
  }
</script>

<div class="block">
  <h2>Apparence</h2>
  <ul class="themes" aria-label="Thèmes">
    <li>
      <button class="theme" class:on={look.activeId === ""} aria-pressed={look.activeId === ""} onclick={() => setTheme("")}>
        <ThemePreview theme={null} />
        <span class="tname"><span class="ellipsis">Par défaut</span>{#if look.activeId === ""}<Check size={14} />{/if}</span>
        <span class="tuni dim ellipsis">{UNIVERSE_LABEL.studio}</span>
      </button>
    </li>
    {#each look.themes as t (t.id)}
      <li>
        <button class="theme" class:on={look.activeId === t.id} aria-pressed={look.activeId === t.id} onclick={() => setTheme(t.id)}>
          <ThemePreview theme={t} />
          <span class="tname"><span class="ellipsis">{t.name}</span>{#if look.activeId === t.id}<Check size={14} />{/if}</span>
          <span class="tuni dim ellipsis">{UNIVERSE_LABEL[resolveLook(t.look).universe]}</span>
        </button>
        <div class="tacts">
          <IconButton size="s" label="Dupliquer {t.name}" onclick={() => startEdit(t, true)}><Copy size={13} /></IconButton>
          {#if !t.builtin}<IconButton size="s" label="Modifier {t.name}" onclick={() => startEdit(t, false)}><Pencil size={13} /></IconButton>{/if}
          <IconButton size="s" label="Exporter {t.name}" onclick={() => doExport(t)}><Download size={13} /></IconButton>
          {#if !t.builtin}<IconButton size="s" label="Supprimer {t.name}" onclick={() => (confirmDelete = t)}><Trash2 size={13} /></IconButton>{/if}
        </div>
      </li>
    {/each}
  </ul>
  <div class="row">
    <Button onclick={() => startEdit(null, true)}><Pencil size={14} /> Créer un thème à partir de l'actuel</Button>
    <Button variant="ghost" onclick={doImport}><Upload size={14} /> Importer</Button>
  </div>
  <p class="dim">Univers de ce thème : {describeLook(currentLook())}. Votre disposition et votre style de visualiseur restent les vôtres dès que vous les changez.</p>
  <div class="row">
    <Button variant="ghost" onclick={followTheme}><RotateCcw size={14} /> Laisser le thème choisir la disposition et le visualiseur</Button>
  </div>
  <label class="check"><input type="checkbox" id="immersive-tools" checked={imm.tools} onchange={(e) => setLayoutTools(e.currentTarget.checked)} /> Commandes de disposition en mode immersif <span class="dim small">(les deux boutons des zones et « Disposition par défaut », en haut à gauche ; masquées, les zones restent comme vous les avez laissées)</span></label>

  <div class="withhelp"><h3>Profil de rendu</h3><Help id="perf.profile" /></div>
  <!-- One choice among four: native radios (arrow keys move the choice), drawn as one segmented control. -->
  <div class="profiles" id="perf-profile" role="radiogroup" aria-label="Profil de rendu">
    <label class="pf"><input type="radio" name="pf" checked={look.profileChoice === "auto"} onchange={() => setProfile("auto")} /> Automatique</label>
    {#each PROFILES as p (p.id)}
      <label class="pf"><input type="radio" name="pf" checked={look.profileChoice === p.id} onchange={() => setProfile(p.id)} /> {p.label}</label>
    {/each}
  </div>
  <p class="dim small" role="status">
    {#if look.profileChoice === "auto"}Choisi d'après cet ordinateur ({look.detected || "détection"}) : {PROFILES.find((p) => p.id === look.profile)?.label}. {/if}{PROFILES.find((p) => p.id === look.profile)?.help}.
  </p>
  {#if look.degrade > 0}
    <p class="small warn">Réductions actives : {DEGRADE_STEPS.slice(0, look.degrade).join(", ")}.
      <Button variant="ghost" onclick={resetDegrade}><RotateCcw size={13} /> Rétablir les effets</Button>
    </p>
  {/if}
</div>

<Modal open={editing !== null} title="Éditeur de thème" description="Aperçu en direct. Les thèmes ne contiennent que des couleurs, des tailles et des fichiers image/vidéo : aucun code." width={720}>
  {#if editing}
    <div class="editor">
      <label class="full">Nom <input type="text" bind:value={editing.name} maxlength="60" /></label>
      <div class="colors">
        {#each COLOR_KEYS as [k, label] (k)}
          <label class="color">
            <input type="color" value={(editing.tokens[k] ?? base[k] ?? "#000000").slice(0, 7)} oninput={(e) => (editing!.tokens[k] = e.currentTarget.value)} />
            <span>{label}</span>
          </label>
        {/each}
      </div>
      {#each issues as i (i)}<p class="small warn" role="alert">{i}</p>{/each}
      <div class="sliders">
        <label>Arrondis <input type="range" min="0" max="24" value={num(editing.tokens["radius-m"], 10)} oninput={(e) => { const v = +e.currentTarget.value; editing!.tokens["radius-s"] = `${Math.round(v * 0.6)}px`; editing!.tokens["radius-m"] = `${v}px`; editing!.tokens["radius-l"] = `${Math.round(v * 1.6)}px`; }} /></label>
        <div class="tk"><span class="tkname"><label for="tk-blur">Flou des panneaux</label><Help id="look.blur" /></span><input id="tk-blur" type="range" min="0" max="32" value={num(editing.tokens["blur"], 0)} oninput={(e) => (editing!.tokens["blur"] = `${e.currentTarget.value}px`)} /></div>
        <div class="tk"><span class="tkname"><label for="tk-opacity">Opacité des panneaux</label><Help id="look.opacity" /></span><input id="tk-opacity" type="range" min="0.2" max="1" step="0.05" value={num(editing.tokens["surface-opacity"], 1)} oninput={(e) => (editing!.tokens["surface-opacity"] = e.currentTarget.value)} /></div>
        <div class="tk"><span class="tkname"><label for="tk-glass">Reflets de verre</label><Help id="look.glass" /></span><input id="tk-glass" type="range" min="0" max="1" step="0.05" value={num(editing.tokens["glass"], 0)} oninput={(e) => (editing!.tokens["glass"] = e.currentTarget.value)} /></div>
        <div class="tk"><span class="tkname"><label for="tk-motion">Vitesse des animations</label><Help id="look.motion" /></span><input id="tk-motion" type="range" min="0" max="2" step="0.1" value={num(editing.tokens["motion-speed"], 1)} oninput={(e) => (editing!.tokens["motion-speed"] = e.currentTarget.value)} /></div>
        <label>Taille du texte <input type="range" min="12" max="18" value={num(editing.tokens["font-size-base"], 14)} oninput={(e) => (editing!.tokens["font-size-base"] = `${e.currentTarget.value}px`)} /></label>
        <label>Police
          <Select value={editing.tokens["font-ui"] ?? FONTS[0]} options={FONTS.map((f) => ({ value: f, label: f.split(",")[0].replaceAll('"', "") }))} onchange={(v) => (editing!.tokens["font-ui"] = v)} />
        </label>
      </div>
      <fieldset>
        <legend>Arrière-plan</legend>
        <div class="row">
          <Select
            label="Animation générée"
            value={editing.background.type === "generated" ? editing.background.src : ""}
            placeholder={`${editing.background.type === "image" ? "Image" : "Vidéo"} : ${editing.background.src}`}
            options={GENERATED.map(([id, label]) => ({ value: id, label: `Animation : ${label}` }))}
            onchange={(v) => (editing!.background = { type: "generated", src: v, tint: editing!.background.tint ?? null })}
          />
          {#if editing.background.type === "generated"}
            <label class="color"><input type="color" value={(editing.background.tint ?? "#8b6cff").slice(0, 7)} oninput={(e) => (editing!.background.tint = e.currentTarget.value)} /> <span>Teinte</span></label>
          {/if}
          <Button variant="ghost" onclick={() => pickAsset("image")}><ImagePlus size={14} /> Image…</Button>
          <Button variant="ghost" onclick={() => pickAsset("video")}><ImagePlus size={14} /> Vidéo…</Button>
          {#if editing.background.type === "video"}<Button variant="ghost" onclick={pickFallback}>Image de secours{editing.background.fallback ? " ✓" : "…"}</Button>{/if}
        </div>
        <p class="dim small">L'aperçu de l'arrière-plan s'affiche après l'enregistrement.</p>
      </fieldset>
      <div class="row end">
        <Button variant="ghost" onclick={cancel}>Annuler</Button>
        <Button variant="primary" onclick={save}>Enregistrer et appliquer</Button>
      </div>
    </div>
  {/if}
</Modal>

<Modal open={confirmDelete !== null} title="Supprimer « {confirmDelete?.name} » ?" description="Le thème et ses fichiers d'arrière-plan copiés dans Myvibes sont supprimés.">
  <div class="row end">
    <Button variant="ghost" onclick={() => (confirmDelete = null)}>Annuler</Button>
    <Button variant="danger" onclick={doDelete}>Supprimer</Button>
  </div>
</Modal>

<style>
  .block { display: flex; flex-direction: column; gap: var(--space-2); }
  h2 { font-size: calc(var(--font-size-base) * 16 / 14); margin-bottom: var(--space-1); }
  h3 { font-size: var(--font-size-base); margin-top: var(--space-3); }
  .themes { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(calc(var(--font-size-base) * 13), 1fr)); gap: var(--space-4) var(--space-3); }
  .themes li { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  /* The preview is the card: no frame of its own around it, a ring when it is the theme in use. */
  .theme { display: flex; flex-direction: column; gap: var(--space-1); padding: 0; border: 0; background: none; cursor: pointer; text-align: left; min-width: 0; }
  .theme :global(.thumb) { box-shadow: 0 0 0 1px var(--c-border); transition: box-shadow var(--dur-fast) ease-out; }
  .theme:hover :global(.thumb) { box-shadow: 0 0 0 1px var(--on-glass-dim); }
  .theme.on :global(.thumb) { box-shadow: 0 0 0 2px var(--c-accent); }
  .tname { display: flex; align-items: center; gap: var(--space-1); margin-top: var(--space-1); font-weight: 600; min-width: 0; }
  .tname :global(svg) { color: var(--on-glass-accent); flex: none; }
  .tuni { font-size: calc(var(--font-size-base) * 12 / 14); }
  .tacts { display: flex; gap: 2px; justify-content: flex-end; }
  .row { display: flex; align-items: center; gap: var(--space-2); flex-wrap: wrap; }
  .check { display: flex; align-items: baseline; gap: var(--space-2); flex-wrap: wrap; margin-top: var(--space-2); }
  .end { justify-content: flex-end; }
  .profiles { display: flex; flex-wrap: wrap; gap: 2px; align-self: flex-start; padding: 2px; border: 1px solid var(--c-border); border-radius: var(--radius-m); background: var(--surface-2); }
  .pf { position: relative; display: grid; place-items: center; min-height: var(--hit); padding: 0 var(--space-4); border-radius: var(--radius-s); cursor: pointer; }
  .pf input { position: absolute; inset: 0; margin: 0; opacity: 0; cursor: pointer; }
  .pf:has(input:checked) { background: var(--c-accent); color: var(--c-accent-text); font-weight: 600; }
  .pf:has(input:focus-visible) { outline: 2px solid var(--c-focus); outline-offset: 2px; }
  .small { font-size: calc(var(--font-size-base) * 12 / 14); margin: 0; }
  .warn { color: var(--on-glass-warning); }
  .editor { display: flex; flex-direction: column; gap: var(--space-3); }
  .full { display: flex; flex-direction: column; gap: var(--space-1); font-size: calc(var(--font-size-base) * 12 / 14); color: var(--c-text-dim); }
  .colors { display: grid; grid-template-columns: repeat(3, 1fr); gap: var(--space-2); }
  .color { display: flex; align-items: center; gap: var(--space-2); font-size: calc(var(--font-size-base) * 13 / 14); }
  .color input { width: 36px; height: 28px; padding: 0; border: 1px solid var(--c-border); border-radius: var(--radius-s); background: none; cursor: pointer; }
  .sliders { display: grid; grid-template-columns: 1fr 1fr; gap: var(--space-2) var(--space-4); }
  .sliders label { display: flex; flex-direction: column; gap: var(--space-1); font-size: calc(var(--font-size-base) * 12 / 14); color: var(--c-text-dim); }
  .tk { display: flex; flex-direction: column; gap: var(--space-1); }
  .tk .tkname { display: flex; align-items: center; gap: var(--space-1); }
  .withhelp { display: flex; align-items: center; gap: var(--space-1); margin-top: var(--space-3); }
  .withhelp h3 { margin-top: 0; }
  fieldset { border: 1px solid var(--c-border); border-radius: var(--radius-m); padding: var(--space-3); display: flex; flex-direction: column; gap: var(--space-2); }
  legend { font-size: calc(var(--font-size-base) * 12 / 14); color: var(--c-text-dim); padding: 0 var(--space-1); }
</style>
