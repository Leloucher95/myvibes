<script lang="ts">
  import { RotateCcw } from "@lucide/svelte";
  import { MediaQuery } from "svelte/reactivity";
  import Button from "./ui/Button.svelte";
  import Select from "./ui/Select.svelte";
  import Help from "./ui/Help.svelte";
  import Visualizer from "./Visualizer.svelte";
  import { currentLook, fxNow, look, PROFILES } from "./appearance.svelte";
  import type { HelpId } from "./help/texts";
  import { COLOR_MODES, DEFAULT_VIZ, DETAILS, STYLES, type VizSettings } from "./viz/settings";
  import { setViz, viz } from "./viz/store.svelte";

  const s = $derived(viz.settings);
  const pct = (v: number) => `${Math.round(v * 100)} %`;

  type Range = { key: "intensity" | "speed" | "size" | "reactivity"; label: string; help: HelpId; min: number; max: number };
  const RANGES: Range[] = [
    { key: "intensity", label: "Intensité", help: "viz.intensity", min: 0.5, max: 2 },
    { key: "speed", label: "Vitesse", help: "viz.speed", min: 0.25, max: 2 },
    { key: "size", label: "Taille", help: "viz.size", min: 0.4, max: 1 },
    { key: "reactivity", label: "Réactivité", help: "viz.reactivity", min: 0, max: 1 },
  ];

  const reducedMotion = new MediaQuery("(prefers-reduced-motion: reduce)");
  const animate = $derived(fxNow().animate);
  const themeStyle = $derived(currentLook().visualizer);
  const profile = $derived(PROFILES.find((p) => p.id === look.profile)?.label ?? "");
  const options = <T extends string>(list: readonly { id: T; label: string }[]) => list.map((x) => ({ value: x.id, label: x.label }));
</script>

<div class="block">
  <h2>Visualiseur</h2>
  <p class="dim">Le visualiseur dessine le signal réellement joué, mesuré par le moteur audio. Il reste immobile quand rien n'est en lecture.</p>

  <div class="preview"><Visualizer /></div>
  {#if !animate}
    <p class="dim small" role="note">Animations désactivées (profil Économie, réduction automatique ou réglage « Animations ») : le visualiseur est dessiné au détail le plus bas. « Celui du thème » devient alors le style simplifié ; un style choisi ici est conservé.</p>
  {/if}
  {#if reducedMotion.current}
    <label class="check"><input type="checkbox" checked={s.force} onchange={(e) => setViz({ force: e.currentTarget.checked })} /> Animer le visualiseur même si Windows réduit les animations</label>
  {/if}

  <div class="fields">
    <div class="name"><label for="viz-style">Style</label><Help id="viz.style" /></div>
    <Select
      id="viz-style"
      value={s.followTheme ? "theme" : s.style}
      options={[{ value: "theme", label: `Celui du thème${themeStyle ? ` (${STYLES.find((x) => x.id === themeStyle)?.label})` : ""}` }, ...options(STYLES)]}
      onchange={(v) => setViz(v === "theme" ? { followTheme: true } : { style: v as VizSettings["style"], followTheme: false })}
    />

    {#each RANGES as r (r.key)}
      <div class="name"><label for="viz-{r.key}">{r.label}</label><Help id={r.help} /></div>
      <div class="range">
        <!-- Stored when the handle is released, not on every step of the drag. -->
        <input id="viz-{r.key}" type="range" min={r.min} max={r.max} step="0.05" value={s[r.key]} oninput={(e) => setViz({ [r.key]: +e.currentTarget.value }, false)} onchange={(e) => setViz({ [r.key]: +e.currentTarget.value })} />
        <span class="val">{pct(s[r.key])}</span>
      </div>
    {/each}

    <div class="name"><label for="viz-detail">Niveau de détail</label><Help id="viz.detail" /></div>
    <div>
      <Select id="viz-detail" value={s.detail} options={options(DETAILS)} onchange={(v) => setViz({ detail: v as VizSettings["detail"] })} />
      {#if animate && s.detail === "high" && look.profile !== "immersif"}
        <p class="dim small">Le profil de performance « {profile} » limite le détail à « Normal ».</p>
      {/if}
    </div>

    <div class="name"><label for="viz-colors">Couleurs</label><Help id="viz.colors" /></div>
    <div class="colors">
      <Select id="viz-colors" value={s.colors} options={options(COLOR_MODES)} onchange={(v) => setViz({ colors: v as VizSettings["colors"] })} />
      {#if s.colors === "duo"}
        <input type="color" aria-label="Première couleur" value={s.colorA} oninput={(e) => setViz({ colorA: e.currentTarget.value }, false)} onchange={(e) => setViz({ colorA: e.currentTarget.value })} />
        <input type="color" aria-label="Seconde couleur" value={s.colorB} oninput={(e) => setViz({ colorB: e.currentTarget.value }, false)} onchange={(e) => setViz({ colorB: e.currentTarget.value })} />
      {/if}
    </div>
  </div>

  <div><Button variant="ghost" onclick={() => setViz({ ...DEFAULT_VIZ })}><RotateCcw size={14} /> Réinitialiser le visualiseur</Button></div>
</div>

<style>
  .block { display: flex; flex-direction: column; gap: var(--space-3); }
  .block p { margin: 0; }
  h2 { font-size: calc(var(--font-size-base) * 16 / 14); }
  .small { font-size: calc(var(--font-size-base) * 12 / 14); margin-top: var(--space-1); }
  .check { display: flex; align-items: center; gap: var(--space-2); }
  .preview { height: 140px; border-radius: var(--radius-m); background: var(--surface-2); box-shadow: var(--edge); overflow: hidden; padding: var(--space-3); }
  .fields { display: grid; grid-template-columns: var(--form-label, minmax(140px, max-content)) minmax(0, 420px); align-items: center; gap: var(--space-2) var(--space-4); }
  .name { display: flex; align-items: center; gap: var(--space-1); }
  .range { display: flex; align-items: center; gap: var(--space-3); }
  .range input { flex: 1; min-width: 0; }
  .val { width: 48px; text-align: right; font-variant-numeric: tabular-nums; color: var(--c-text-dim); font-size: calc(var(--font-size-base) * 12 / 14); }
  .colors { display: flex; align-items: center; gap: var(--space-2); flex-wrap: wrap; }
  input[type="color"] { width: var(--hit); height: var(--hit); padding: 2px; border: 1px solid var(--c-border); border-radius: var(--radius-s); background: var(--surface-2); cursor: pointer; }
</style>
