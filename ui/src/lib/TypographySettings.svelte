<script lang="ts">
  import { onMount } from "svelte";
  import { Plus, RotateCcw } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import Select from "./ui/Select.svelte";
  import Help from "./ui/Help.svelte";
  import { DEFAULT_TYPO, WEIGHTS } from "./typo";
  import { addFont, detectFonts, setTypo, typo } from "./typo.svelte";

  const s = $derived(typo.settings);
  let other = $state("");
  let otherError = $state("");
  let themeSize = $state(14);

  onMount(() => {
    detectFonts();
    themeSize = parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--font-size-base")) || 14;
  });

  type Role = "ui" | "display" | "lyrics";
  const ROLES: { key: Role; label: string; theme: string }[] = [
    { key: "ui", label: "Interface", theme: "Celle du thème" },
    { key: "display", label: "Titres", theme: "Celle du thème" },
    { key: "lyrics", label: "Paroles", theme: "Comme l'interface" },
  ];

  // A stored font that is no longer on this computer stays visible, so the user knows why the look changed.
  const options = (r: (typeof ROLES)[number]) => [
    { value: "", label: r.theme },
    ...(s[r.key] && !typo.installed.includes(s[r.key]) ? [{ value: s[r.key], label: `${s[r.key]} (non installée : police de remplacement)` }] : []),
    ...typo.installed.map((f) => ({ value: f, label: f })),
  ];

  function add(e: SubmitEvent) {
    e.preventDefault();
    if (!other.trim()) return;
    if (addFont(other)) {
      other = "";
      otherError = "";
    } else otherError = "Cette police n'est pas installée sur cet ordinateur (vérifiez son nom exact).";
  }

  const num = (e: Event) => +(e.currentTarget as HTMLInputElement).value;
  const em = (v: number) => `${v > 0 ? "+" : v < 0 ? "−" : ""}${Math.abs(v).toFixed(2).replace(".", ",")} em`;
</script>

<div class="block">
  <h2>Typographie</h2>
  <p class="dim">Ces choix s'ajoutent au thème : en changer ne les efface pas. Seules les polices trouvées sur cet ordinateur sont proposées.</p>

  <div class="fields">
    {#each ROLES as r (r.key)}
      <label for="typo-{r.key}">{r.label}</label>
      <Select id="typo-{r.key}" value={s[r.key]} options={options(r)} onchange={(v) => setTypo({ [r.key]: v })} />
    {/each}

    <label for="typo-other">Autre police installée</label>
    <form class="row" onsubmit={add}>
      <input id="typo-other" type="text" bind:value={other} oninput={() => (otherError = "")} placeholder="Nom exact, par exemple Inter" aria-describedby={otherError ? "typo-other-err" : undefined} aria-invalid={otherError ? "true" : undefined} />
      <Button type="submit"><Plus size={14} /> Ajouter</Button>
    </form>
    {#if otherError}<p id="typo-other-err" class="err small wide" role="alert">{otherError}</p>{/if}

    <label for="typo-size">Taille du texte</label>
    <div class="range">
      <input id="typo-size" type="range" min="12" max="18" step="1" value={s.size ?? themeSize} aria-valuetext={s.size === null ? "celle du thème" : `${s.size} pixels`} oninput={(e) => setTypo({ size: num(e) }, false)} onchange={(e) => setTypo({ size: num(e) })} />
      <span class="val">{s.size === null ? "thème" : `${s.size} px`}</span>
    </div>

    <label for="typo-weight">Épaisseur</label>
    <div class="range">
      <input id="typo-weight" type="range" min="300" max="700" step="100" value={s.weight} aria-valuetext={WEIGHTS[s.weight]} oninput={(e) => setTypo({ weight: num(e) }, false)} onchange={(e) => setTypo({ weight: num(e) })} />
      <span class="val">{WEIGHTS[s.weight]}</span>
    </div>

    <div class="name"><label for="typo-spacing">Espacement des lettres</label><Help id="typo.spacing" /></div>
    <div class="range">
      <input id="typo-spacing" type="range" min="-0.02" max="0.1" step="0.01" value={s.spacing} aria-valuetext={em(s.spacing)} oninput={(e) => setTypo({ spacing: num(e) }, false)} onchange={(e) => setTypo({ spacing: num(e) })} />
      <span class="val">{em(s.spacing)}</span>
    </div>

    <div class="name"><label for="typo-line">Hauteur de ligne</label><Help id="typo.line" /></div>
    <div class="range">
      <input id="typo-line" type="range" min="1.2" max="1.8" step="0.05" value={s.line} aria-valuetext={s.line.toFixed(2).replace(".", ",")} oninput={(e) => setTypo({ line: num(e) }, false)} onchange={(e) => setTypo({ line: num(e) })} />
      <span class="val">{s.line.toFixed(2).replace(".", ",")}</span>
    </div>
  </div>

  <div class="preview" role="group" aria-label="Aperçu">
    <p class="ptitle">Titre d'un album</p>
    <p>Le texte courant de l'interface : listes de titres, réglages, messages. Portez ce vieux whisky au juge blond qui fume.</p>
    <p class="plyric">Une ligne de paroles, telle qu'elle s'affiche pendant la lecture</p>
  </div>

  <div><Button variant="ghost" onclick={() => setTypo({ ...DEFAULT_TYPO, extra: s.extra })}><RotateCcw size={14} /> Réinitialiser la typographie</Button></div>
</div>

<style>
  .block { display: flex; flex-direction: column; gap: var(--space-3); }
  .block p { margin: 0; }
  h2 { font-size: calc(var(--font-size-base) * 16 / 14); }
  .small { font-size: calc(var(--font-size-base) * 12 / 14); }
  .err { color: var(--on-glass-danger); }
  .fields { display: grid; grid-template-columns: var(--form-label, minmax(140px, max-content)) minmax(0, 420px); align-items: center; gap: var(--space-2) var(--space-4); }
  .wide { grid-column: 2; }
  .name { display: flex; align-items: center; gap: var(--space-1); }
  .row { display: flex; gap: var(--space-2); }
  .row input { flex: 1; min-width: 0; }
  .range { display: flex; align-items: center; gap: var(--space-3); }
  .range input { flex: 1; min-width: 0; }
  .val { width: 72px; text-align: right; font-variant-numeric: tabular-nums; color: var(--c-text-dim); font-size: calc(var(--font-size-base) * 12 / 14); }
  .preview { display: flex; flex-direction: column; gap: var(--space-2); padding: var(--space-4); border-radius: var(--radius-m); background: var(--surface-2); box-shadow: var(--edge); max-width: 65ch; }
  .ptitle { font-family: var(--font-display); font-size: 1.5em; font-weight: 600; }
  .plyric { font-family: var(--font-lyrics, var(--font-ui)); font-size: 1.3em; font-weight: 600; }
</style>
