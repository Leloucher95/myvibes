<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { Film, Trash2, ImagePlus, Image as ImageIcon } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import IconButton from "./ui/IconButton.svelte";
  import { look, setFx } from "./appearance.svelte";
  import { sceneState, setScene, refreshScenes, scenesApi, PRESETS, type SceneChoice, type Scene } from "./scene.svelte";
  import { comboState, saveCombo, applyCombo, deleteCombo } from "./combos.svelte";
  import { toast } from "./toast.svelte";
  import { openSettings } from "./nav.svelte";

  const PRESET_LABEL: Record<string, string> = { none: "Aucun", aurora: "Aurore", particles: "Particules", waves: "Vagues", grid: "Grille", stars: "Étoiles" };
  const IMAGES = ["jpg", "jpeg", "png", "webp", "avif"];
  const VIDEOS = ["mp4", "webm"];

  // Starts from the saved tint, else the theme accent (read from the tokens, nothing hard-coded).
  const accent = () => getComputedStyle(document.documentElement).getPropertyValue("--c-accent").trim().slice(0, 7);
  let tint = $state(sceneState.choice.kind === "generated" && sceneState.choice.tint ? sceneState.choice.tint : accent());
  let comboName = $state("");

  const same = (a: SceneChoice, b: SceneChoice) => JSON.stringify(a) === JSON.stringify(b);
  const isPreset = (p: string) => sceneState.choice.kind === "generated" && sceneState.choice.preset === p;
  const mediaThemes = $derived(look.themes.filter((t) => t.background.type !== "generated" && t.backgroundPath));

  async function pick(c: SceneChoice) {
    await setScene(c);
  }

  async function addScene() {
    const f = await open({ title: "Image ou vidéo d'arrière-plan", filters: [{ name: "Images et vidéos", extensions: [...IMAGES, ...VIDEOS] }] });
    if (typeof f !== "string") return;
    try {
      const s = await scenesApi.add(f);
      await refreshScenes();
      await setScene({ kind: "file", sceneId: s.id });
    } catch (e) {
      toast(String(e), "error");
    }
  }

  async function setFallback(s: Scene) {
    const f = await open({ title: "Image de secours (si la vidéo ne peut pas être lue)", filters: [{ name: "Images", extensions: IMAGES }] });
    if (typeof f !== "string") return;
    try {
      await scenesApi.setFallback(s.id, f);
      await refreshScenes();
    } catch (e) {
      toast(String(e), "error");
    }
  }

  async function removeScene(s: Scene) {
    await scenesApi.remove(s.id);
    if (same(sceneState.choice, { kind: "file", sceneId: s.id })) await setScene({ kind: "theme" });
    await refreshScenes();
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    await saveCombo(comboName);
    toast(`Combinaison « ${comboName.trim()} » enregistrée.`, "success");
    comboName = "";
  }
</script>

<div class="block">
  <h2>Arrière-plan</h2>
  <p class="dim">L'arrière-plan est indépendant du thème : changer l'un ne modifie pas l'autre.</p>

  <div class="grid" role="group" aria-label="Choix de l'arrière-plan">
    <button class="opt" aria-pressed={same(sceneState.choice, { kind: "theme" })} onclick={() => pick({ kind: "theme" })}>Celui du thème</button>
    <button class="opt" aria-pressed={same(sceneState.choice, { kind: "cover" })} onclick={() => pick({ kind: "cover" })} title="Les couleurs de la pochette, adoucies ; le fond du thème quand le titre n'a pas de pochette">Pochette du titre en cours</button>
    {#each PRESETS as p (p)}
      <button class="opt" aria-pressed={isPreset(p)} onclick={() => pick({ kind: "generated", preset: p, tint: p === "none" ? null : tint })}>{PRESET_LABEL[p]}</button>
    {/each}
    {#each mediaThemes as t (t.id)}
      <button class="opt" aria-pressed={same(sceneState.choice, { kind: "themeBg", themeId: t.id })} onclick={() => pick({ kind: "themeBg", themeId: t.id })}>Fond de {t.name}</button>
    {/each}
    {#each sceneState.scenes as s (s.id)}
      <div class="opt scene" class:on={same(sceneState.choice, { kind: "file", sceneId: s.id })}>
        <button class="pickscene" aria-pressed={same(sceneState.choice, { kind: "file", sceneId: s.id })} onclick={() => pick({ kind: "file", sceneId: s.id })}>
          {s.name} <span class="dim small">({s.kind === "video" ? "vidéo" : "image"})</span>
        </button>
        {#if s.kind === "video"}
          <IconButton size="s" label="Image de secours pour {s.name}{s.fallbackPath ? ' (définie)' : ''}" onclick={() => setFallback(s)}><ImageIcon size={14} /></IconButton>
        {/if}
        <IconButton size="s" label="Supprimer la scène {s.name}" onclick={() => removeScene(s)}><Trash2 size={14} /></IconButton>
      </div>
    {/each}
  </div>
  <div class="row">
    <Button onclick={addScene}><ImagePlus size={16} /> Ajouter une image ou une vidéo…</Button>
    <label class="tint">
      <input
        type="color"
        value={tint}
        oninput={(e) => (tint = e.currentTarget.value)}
        onchange={() => {
          if (sceneState.choice.kind === "generated" && sceneState.choice.preset !== "none") pick({ ...sceneState.choice, tint });
        }}
      />
      Teinte des animations générées
    </label>
  </div>
  <p class="dim small">Vos images et vidéos sont copiées dans le dossier de Myvibes : l'original n'est ni déplacé ni modifié, et supprimer une scène n'efface que cette copie.</p>

  <div><Button variant="ghost" onclick={() => openSettings("scenes")}><Film size={16} /> Parcourir les scènes à télécharger</Button></div>

  <h3>Effets</h3>
  <label class="check"><input type="checkbox" checked={look.fx.video} onchange={(e) => setFx({ ...look.fx, video: e.currentTarget.checked })} /> Vidéos d'arrière-plan <span class="dim small">(lit les fonds vidéo ; sinon leur image fixe est affichée, ce qui économise le processeur)</span></label>
  <label class="check"><input type="checkbox" checked={look.fx.animations} onchange={(e) => setFx({ ...look.fx, animations: e.currentTarget.checked })} /> Animations <span class="dim small">(anime les fonds générés et le visualiseur complet ; désactivées, les fonds restent fixes et le visualiseur passe au style simplifié)</span></label>
  <label class="check"><input type="checkbox" checked={look.fx.blur} onchange={(e) => setFx({ ...look.fx, blur: e.currentTarget.checked })} /> Flou des panneaux <span class="dim small">(rend l'arrière-plan flou derrière les panneaux ; plus joli, mais demande plus à la carte graphique)</span></label>
  {#if look.profile === "eco"}<p class="dim small">Le profil Économie les désactive tous.</p>{/if}

  <h3>Combinaisons enregistrées</h3>
  {#if comboState.list.length}
    <ul class="combos">
      {#each comboState.list as c (c.name)}
        <li>
          <span class="ellipsis">{c.name}</span>
          <Button variant="ghost" onclick={() => applyCombo(c)}>Appliquer</Button>
          <IconButton size="s" label="Supprimer la combinaison {c.name}" onclick={() => deleteCombo(c.name)}><Trash2 size={14} /></IconButton>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="dim small">Aucune pour l'instant : choisissez un thème et un arrière-plan, puis enregistrez-les ensemble.</p>
  {/if}
  <form class="row" onsubmit={save}>
    <input type="text" bind:value={comboName} placeholder="Nom (ex. Soirée nature)" aria-label="Nom de la combinaison" maxlength="60" required />
    <Button type="submit">Enregistrer la combinaison actuelle</Button>
  </form>
</div>

<style>
  .block { display: flex; flex-direction: column; gap: var(--space-2); }
  .block p { margin: 0; }
  h2 { font-size: calc(var(--font-size-base) * 16 / 14); margin-bottom: var(--space-1); }
  h3 { font-size: var(--font-size-base); margin: var(--space-3) 0 0; }
  .small { font-size: calc(var(--font-size-base) * 12 / 14); }
  .grid { display: flex; flex-wrap: wrap; gap: var(--space-2); }
  .opt {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    min-height: 36px;
    padding: 0 var(--space-3);
    border: 1px solid var(--c-border);
    border-radius: var(--radius-m);
    background: var(--surface-2);
    color: var(--c-text);
    font: inherit;
    cursor: pointer;
    transition: border-color var(--dur-fast) ease-out;
  }
  .opt[aria-pressed="true"], .opt.on { border-color: var(--c-accent); box-shadow: 0 0 0 1px var(--c-accent); }
  .scene { padding-right: var(--space-1); cursor: default; }
  .pickscene { border: 0; background: none; color: inherit; font: inherit; cursor: pointer; padding: 0; }
  .row { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2); }
  .row input[type="text"] { flex: 1 1 220px; }
  .tint { display: inline-flex; align-items: center; gap: var(--space-2); font-size: calc(var(--font-size-base) * 13 / 14); }
  .tint input { width: 36px; height: 28px; padding: 0; border: 1px solid var(--c-border); border-radius: var(--radius-s); background: none; cursor: pointer; }
  .check { display: flex; align-items: baseline; gap: var(--space-2); flex-wrap: wrap; }
  .combos { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-1); }
  .combos li { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-1) var(--space-3); background: var(--surface-2); border-radius: var(--radius-s); }
  .combos .ellipsis { flex: 1; min-width: 0; }
</style>
