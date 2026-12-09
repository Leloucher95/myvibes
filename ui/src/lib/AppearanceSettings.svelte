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
    PROFILES, DEGRADE_STEPS, type Theme, type ThemeEntry, setShell, shownShell, syncLook, DEFAULT_THEME, setGenCovers,
  } from "./appearance.svelte";
  import { toast } from "./toast.svelte";
  import { describeLook, resolveLook, LAYOUT_NAMES, LOOK_NAMES, UNIVERSE_LABEL } from "./universe";
  import { STYLES } from "./viz/settings";
  import { fontStack } from "./typo";
  import { detectFonts, typo } from "./typo.svelte";
  import { untrack } from "svelte";
  import ThemePreview from "./ThemePreview.svelte";
  import { followThemeLayout } from "./layout.svelte";
  import { imm, resetLayout, setLayoutTools } from "./immersive.svelte";
  import { setViz } from "./viz/store.svelte";

  const COLOR_KEYS: [string, string][] = [
    ["c-bg", "Fond"], ["c-surface", "Panneaux"], ["c-surface-2", "Panneaux (survol)"], ["c-border", "Bordures"],
    ["c-text", "Texte"], ["c-text-dim", "Texte secondaire"], ["c-accent", "Accent"], ["c-accent-text", "Texte sur l'accent"],
    ["c-focus", "Focus clavier"], ["c-danger", "Erreur"], ["c-success", "Succès"], ["c-warning", "Avertissement"],
  ];
  const SHADOWS = [
    { value: "", label: "Par défaut" },
    { value: "none", label: "Aucune" },
    { value: "0 4px 12px rgb(0 0 0 / 0.25)", label: "Légère" },
    { value: "0 8px 24px rgb(0 0 0 / 0.35)", label: "Normale" },
    { value: "0 16px 48px rgb(0 0 0 / 0.5)", label: "Profonde" },
  ];
  const FONT_ROLES = [["font-ui", "Police de l'interface"], ["font-display", "Police des titres"]] as const;
  // What the theme says of its universe: each choice among what Myvibes provides.
  const named = (names: Record<string, string>) => Object.entries(names).map(([value, label]) => ({ value, label }));
  const LOOKS: { key: string; label: string; options: { value: string; label: string }[] }[] = [
    { key: "universe", label: "Composition", options: named(UNIVERSE_LABEL) },
    { key: "material", label: "Panneaux", options: named(LOOK_NAMES.material) },
    { key: "player", label: "Lecteur", options: named(LOOK_NAMES.player) },
    { key: "mini", label: "Mini-lecteur", options: named(LOOK_NAMES.mini) },
    { key: "visualizer", label: "Visualiseur", options: [{ value: "", label: "Au choix de l'utilisateur" }, ...STYLES.map((s) => ({ value: s.id as string, label: s.label }))] },
    { key: "layout", label: "Accueil", options: [{ value: "", label: "Standard" }, ...named(LAYOUT_NAMES)] },
  ];

  // The first family of a font token: the font the theme asks for.
  const family = (v: string | undefined) => (v ?? "").split(",")[0].replaceAll(/["']/g, "").trim();
  const fontOptions = (current: string) => [
    { value: "", label: "Par défaut" },
    ...(current && !typo.installed.includes(current) ? [{ value: current, label: `${current} (non installée ici)` }] : []),
    ...typo.installed.map((f) => ({ value: f, label: f })),
  ];
  function setToken(k: string, v: string) {
    if (!editing) return;
    if (v) editing.tokens[k] = v;
    else delete editing.tokens[k];
  }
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
    // The choices the model leaves out are shown as what they amount to.
    copy.look = { ...Object.fromEntries(Object.entries(resolveLook(copy.look)).filter(([k, v]) => v !== null && k !== "immersive" && k !== "scene")), ...copy.look };
    detectFonts();
    editing = copy;
    editingFrom = src;
    look.previewing = true;
  }

  function setLook(k: string, v: string) {
    if (!editing) return;
    const lk = (editing.look ??= {});
    if (v) lk[k] = v;
    else delete lk[k];
  }

  function endPreview() {
    editing = null;
    look.previewing = false;
    look.draft = null;
    syncLook();
  }

  // Home layout, immersive zones and visualizer style go back to what each theme suggests.
  const SHELLS = [
    { id: "classic", label: "Classique", help: "Barre latérale, contenu, lecteur en bas" },
    { id: "panes", label: "Panneaux flottants", help: "Deux panneaux à gauche, rail de raccourcis, lecteur en pilule" },
    { id: "ondify", label: "Ondify", help: "Un panneau à gauche avec la bibliothèque, recherche en haut, lecteur flottant" },
  ] as const;

  async function followTheme() {
    await Promise.all([followThemeLayout(), resetLayout(), setViz({ followTheme: true }), setShell("theme")]);
    toast("L'accueil, la disposition de la fenêtre, les zones du mode immersif et le visualiseur suivent de nouveau le thème.", "success");
  }

  // Live preview while editing; the saved theme comes back on cancel.
  $effect(() => {
    if (!editing) return;
    const draft = $state.snapshot(editing.look) ?? null;
    const tokens = $state.snapshot(editing.tokens);
    // The universe first: the glass floor is computed for the material in place.
    untrack(() => {
      look.draft = draft;
      syncLook();
      applyTokens(tokens);
    });
  });

  function cancel() {
    endPreview();
    applyTokens(active()?.tokens ?? {});
  }

  async function save() {
    if (!editing) return;
    try {
      const from = editingFrom?.backgroundPath ? editingFrom.backgroundPath.replace(/[\\/][^\\/]+$/, "") : null;
      const saved = await themesApi.save($state.snapshot(editing), from);
      look.themes = await themesApi.list();
      endPreview();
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
    if (look.activeId === confirmDelete.id) await setTheme(DEFAULT_THEME);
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
  <label class="check"><input type="checkbox" id="gen-covers" checked={look.genCovers} onchange={(e) => setGenCovers(e.currentTarget.checked)} /> Pochettes générées pour les morceaux sans image <span class="dim small">(dessinées à partir de l'album, ou du titre s'il n'y en a pas ; jamais enregistrées ; désactivées, l'icône de note revient)</span></label>

  <h3>Disposition de la fenêtre</h3>
  <!-- One choice among two, each with a fixed sketch of its architecture. -->
  <div class="archs" id="shell-layout" role="radiogroup" aria-label="Disposition de la fenêtre">
    {#each SHELLS as s (s.id)}
      <label class="arch">
        <input type="radio" name="shell" checked={shownShell() === s.id} onchange={() => setShell(s.id)} />
        <span class="plan {s.id}" aria-hidden="true">
          {#if s.id === "classic"}<i class="side"></i><i class="main"></i><i class="bar"></i>{:else if s.id === "panes"}<i class="p1"></i><i class="p2"></i><i class="main"></i><i class="rail"></i><i class="pill"></i>{:else}<i class="side"></i><i class="find"></i><i class="float"></i>{/if}
        </span>
        <span class="an">{s.label}</span>
        <span class="dim small">{s.help}</span>
      </label>
    {/each}
  </div>
  <p class="dim small">{look.shell === "theme" ? "Choisie par le thème actif." : "Votre choix, quel que soit le thème."}</p>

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
        {#each FONT_ROLES as [k, label] (k)}
          <label>{label}
            <Select value={family(editing.tokens[k])} options={fontOptions(family(editing.tokens[k]))} onchange={(v) => setToken(k, v ? fontStack(v) : "")} />
          </label>
        {/each}
        <label>Ombres
          <Select value={editing.tokens["shadow"] ?? ""} placeholder="Celle du modèle" options={SHADOWS} onchange={(v) => setToken("shadow", v)} />
        </label>
      </div>
      <p class="dim small">Toutes les polices trouvées sur cet ordinateur sont proposées ; une police absente de la liste s'ajoute par son nom dans Réglages › Typographie.</p>
      <fieldset>
        <legend>Univers</legend>
        <div class="sliders">
          {#each LOOKS as l (l.key)}
            <label>{l.label}
              <Select value={editing.look?.[l.key] ?? ""} options={l.options} onchange={(v) => setLook(l.key, v)} />
            </label>
          {/each}
        </div>
        <p class="dim small">La composition règle la place des panneaux dans la fenêtre et en mode immersif ; l'accueil et le visualiseur ne changent que si vous ne les avez pas choisis vous-même.</p>
      </fieldset>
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
  .archs { display: flex; flex-wrap: wrap; gap: var(--space-3); }
  .arch { position: relative; display: flex; flex-direction: column; gap: var(--space-1); width: 200px; padding: var(--space-2); border: 1px solid var(--c-border); border-radius: var(--radius-m); background: var(--surface-2); cursor: pointer; }
  .arch input { position: absolute; inset: 0; margin: 0; opacity: 0; cursor: pointer; }
  .arch:has(input:checked) { border-color: var(--c-accent); box-shadow: 0 0 0 1px var(--c-accent); }
  .arch:has(input:focus-visible) { outline: 2px solid var(--c-focus); outline-offset: 2px; }
  .an { font-weight: 600; }
  /* The sketch: the blocks of the window, to scale, in the colours of the theme. */
  .plan { position: relative; display: block; height: 104px; border-radius: var(--radius-s); background: var(--c-bg); overflow: hidden; }
  .plan i { position: absolute; background: var(--c-surface-2); border: 1px solid var(--c-border); }
  .classic .side { inset: 0 auto 18px 0; width: 40px; border-width: 0 1px 0 0; background: transparent; }
  .classic .main { inset: 6px 0 18px 40px; border-radius: 6px 0 0 0; }
  .classic .bar { inset: auto 0 0 0; height: 18px; border-width: 1px 0 0; }
  .panes i { border-color: var(--c-text-dim); border-radius: 6px; }
  .panes .p1 { left: 6px; top: 6px; width: 36px; height: 38px; }
  .panes .p2 { left: 6px; top: 48px; width: 36px; height: 30px; }
  .panes .main { left: 48px; right: 22px; top: 6px; height: 72px; }
  .panes .rail { right: 6px; top: 6px; width: 10px; height: 34px; border-radius: 5px; }
  .panes .pill { left: 22%; right: 22%; bottom: 6px; height: 12px; border-radius: 6px; }
  .ondify i { border-radius: 6px; }
  .ondify .side { left: 6px; top: 6px; bottom: 26px; width: 46px; }
  .ondify .find { left: 60px; top: 8px; width: 64px; height: 9px; border-radius: 3px; }
  .ondify .float { left: 6px; right: 6px; bottom: 6px; height: 14px; }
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
