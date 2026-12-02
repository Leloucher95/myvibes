<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onDestroy } from "svelte";
  import { Save, Trash2, RotateCcw } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import IconButton from "./ui/IconButton.svelte";
  import Select from "./ui/Select.svelte";
  import Help from "./ui/Help.svelte";
  import { FREQS, bandName, bandNote, fmtDb } from "./eq";
  import { imm } from "./immersive.svelte";
  import { player, getSetting, setSetting } from "./api";
  import { ps } from "./player.svelte";
  import { toast } from "./toast.svelte";

  interface Band { freq: number; gain: number; q: number }
  interface Eq { enabled: boolean; preamp: number; bass: number; treble: number; bands: Band[] }

  // Gains for the 10-band layout; 5-band presets are derived by interpolation.
  const PRESETS: Record<string, number[]> = {
    Plat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    "Basses +": [6, 5, 4, 2, 0, 0, 0, 0, 0, 0],
    "Aigus +": [0, 0, 0, 0, 0, 1, 2, 4, 5, 6],
    Vocal: [-2, -1, 0, 2, 4, 4, 3, 1, 0, -1],
    Rock: [4, 3, 1, -1, -2, -1, 1, 3, 4, 4],
    Électro: [5, 4, 1, 0, -2, 0, 1, 3, 4, 5],
    Classique: [0, 0, 0, 0, 0, 0, -2, -2, -2, -4],
    Jazz: [3, 2, 1, 2, -1, -1, 0, 1, 2, 3],
    "Écoute faible": [6, 4, 2, 0, -1, 0, 0, 2, 4, 5],
  };

  const label = (f: number) => (f >= 1000 ? `${f / 1000}k` : `${f}`);
  const interp = (gains: number[], freqs: number[]) =>
    freqs.map((f) => {
      const ref = FREQS["10"];
      const i = ref.findIndex((r) => r >= f);
      if (i <= 0) return gains[0];
      const t = Math.log(f / ref[i - 1]) / Math.log(ref[i] / ref[i - 1]);
      return Math.round((gains[i - 1] + t * (gains[i] - gains[i - 1])) * 2) / 2;
    });

  let layout = $state<"10" | "5">("10");
  let presetPick = $state("");
  let eq = $state<Eq>({ enabled: false, preamp: 0, bass: 0, treble: 0, bands: FREQS["10"].map((freq) => ({ freq, gain: 0, q: 1.1 })) });
  let custom = $state<Record<string, Eq>>({});
  let devices = $state<string[]>([]);
  let defaultDevice = $state<string | null>(null);
  let device = $state("");
  let presetName = $state("");
  let hot = $state<number | null>(null); // index of the band under the pointer or the focus
  let comparing = $state(false);

  // Before/after: the engine lets the signal through untouched; nothing is changed or saved.
  function compare(on: boolean) {
    comparing = on;
    player({ type: "eqBypass", on });
  }
  // Also when the immersive mode covers this screen: it stays mounted but can no longer be reached.
  $effect(() => {
    if ((!eq.enabled || imm.open) && comparing) compare(false);
  });
  onDestroy(() => {
    if (comparing) player({ type: "eqBypass", on: false });
  });

  (async () => {
    const saved = await getSetting("audio.eq");
    if (saved) {
      eq = JSON.parse(saved);
      layout = eq.bands.length === 5 ? "5" : "10";
    }
    custom = JSON.parse((await getSetting("audio.eqPresets")) ?? "{}");
    device = (await getSetting("audio.device")) ?? "";
    const d = await invoke<{ devices: string[]; default: string | null }>("audio_devices");
    devices = d.devices;
    defaultDevice = d.default;
  })();

  let pending: ReturnType<typeof setTimeout> | undefined;
  function push() {
    // Coalesce slider drags: the filter is recomputed on the audio thread at most every 60 ms.
    clearTimeout(pending);
    pending = setTimeout(() => player({ type: "eq", settings: $state.snapshot(eq) as Eq }), 60);
  }

  function setLayout(l: "10" | "5") {
    layout = l;
    eq.bands = FREQS[l].map((freq) => ({ freq, gain: 0, q: l === "5" ? 0.7 : 1.1 }));
    push();
  }

  function applyPreset(name: string) {
    if (custom[name]) {
      eq = structuredClone($state.snapshot(custom[name])) as Eq;
      layout = eq.bands.length === 5 ? "5" : "10";
    } else {
      const g = layout === "10" ? PRESETS[name] : interp(PRESETS[name], FREQS["5"]);
      eq.bands = eq.bands.map((b, i) => ({ ...b, gain: g[i] }));
      eq.bass = 0;
      eq.treble = 0;
      // Leave headroom so boosts never clip: preamp = -(largest boost).
      eq.preamp = -Math.max(0, ...g);
    }
    eq.enabled = true;
    push();
  }

  async function savePreset(e: SubmitEvent) {
    e.preventDefault();
    const name = presetName.trim();
    if (!name) return;
    custom[name] = structuredClone($state.snapshot(eq)) as Eq;
    await setSetting("audio.eqPresets", JSON.stringify(custom));
    presetName = "";
    toast(`Préréglage « ${name} » enregistré.`, "success");
  }

  async function deletePreset(name: string) {
    delete custom[name];
    await setSetting("audio.eqPresets", JSON.stringify(custom));
  }

  const maxBoost = $derived(Math.max(0, eq.bass, eq.treble, ...eq.bands.map((b) => b.gain)));
  const clipRisk = $derived(eq.enabled && maxBoost + eq.preamp > 0.5);

  function setDevice(name: string) {
    device = name;
    player({ type: "device", name: name || null });
  }
</script>

<div class="block">
  <h2>Audio</h2>

  <label class="row">
    Sortie
    <Select value={device} options={[{ value: "", label: `Périphérique par défaut de Windows${defaultDevice ? ` (${defaultDevice})` : ""}` }, ...devices.map((d) => ({ value: d, label: d }))]} onchange={setDevice} />
  </label>
  {#if !ps.deviceOk}<p class="warn small">Aucune sortie audio disponible : branchez un casque ou des haut-parleurs.</p>{/if}

  <div class="eqhead">
    <label class="check"><input type="checkbox" bind:checked={eq.enabled} onchange={push} /> Égaliseur</label>
    <Select label="Nombre de bandes" value={layout} options={[{ value: "10", label: "10 bandes" }, { value: "5", label: "5 bandes" }]} onchange={(v) => setLayout(v as "10" | "5")} />
    <!-- Used as a menu: it applies the preset and goes back to its placeholder. -->
    <Select label="Préréglage" bind:value={presetPick} placeholder="Préréglages…" options={[...Object.keys(PRESETS).map((p) => ({ value: p, label: p })), ...Object.keys(custom).map((p) => ({ value: p, label: `★ ${p}` }))]} onchange={(v) => { applyPreset(v); presetPick = ""; }} />
    <Help id="eq.presets" />
    <IconButton label="Remettre à plat" onclick={() => applyPreset("Plat")}><RotateCcw size={14} /></IconButton>
    <Button aria-pressed={comparing} disabled={!eq.enabled} onclick={() => compare(!comparing)}>{comparing ? "Vous écoutez sans égaliseur" : "Comparer sans égaliseur"}</Button>
    <Help id="eq.compare" />
  </div>

  <div class="eq" class:off={!eq.enabled}>
    <div class="col pre">
      <span class="v">{eq.preamp > 0 ? "+" : ""}{eq.preamp.toFixed(1)}</span>
      <input type="range" min="-24" max="12" step="0.5" bind:value={eq.preamp} oninput={push} aria-label="Préamplification en décibels" title="Préamplification : niveau général avant l'égalisation" />
      <span class="f">Préampli</span>
    </div>
    {#each eq.bands as b, i (b.freq)}
      <!-- svelte-ignore a11y_no_static_element_interactions (only shows the band's note; the slider itself is the control) -->
      <div class="col" onpointerenter={() => (hot = i)} onfocusin={() => (hot = i)}>
        <span class="v">{b.gain > 0 ? "+" : ""}{b.gain.toFixed(1)}</span>
        <input type="range" min="-15" max="15" step="0.5" bind:value={eq.bands[i].gain} oninput={push} aria-label="Bande {bandName(b.freq)} ({bandNote(b.freq)}), en décibels" title="{bandName(b.freq)} : {bandNote(b.freq)}" />
        <span class="f">{label(b.freq)}</span>
      </div>
    {/each}
  </div>
  <div class="notes">
    <p class="name small">
      <span>{#if hot !== null && eq.bands[hot]}<b>{bandName(eq.bands[hot].freq)} : {fmtDb(eq.bands[hot].gain)}</b> <span class="dim">({bandNote(eq.bands[hot].freq)})</span>{:else}<span class="dim">Survolez ou sélectionnez une bande pour voir ce qu'elle change.</span>{/if}</span>
      <Help id="eq.bands" />
    </p>
    <p class="name small">
      <span><b>Préampli : {fmtDb(eq.preamp)}</b> <span class="dim">(niveau général avant l'égalisation ; trop haut, le son sature)</span></span>
      <Help id="eq.preamp" />
    </p>
  </div>
  <div class="shelves">
    <div class="shelf">
      <div class="name"><label for="eq-bass">Basses : {fmtDb(eq.bass)}</label><Help id="eq.bass" /></div>
      <span class="dim">(renforce ou atténue tous les graves, autour de 100 Hz et en dessous)</span>
      <input id="eq-bass" type="range" min="-15" max="15" step="0.5" bind:value={eq.bass} oninput={push} />
    </div>
    <div class="shelf">
      <div class="name"><label for="eq-treble">Aigus : {fmtDb(eq.treble)}</label><Help id="eq.treble" /></div>
      <span class="dim">(renforce ou atténue tous les aigus, autour de 8 kHz et au-dessus)</span>
      <input id="eq-treble" type="range" min="-15" max="15" step="0.5" bind:value={eq.treble} oninput={push} />
    </div>
  </div>
  {#if clipRisk}
    <p class="warn small">Risque de saturation : baissez la préamplification à {(-maxBoost).toFixed(1)} dB. (Un limiteur empêche toute distorsion forte, mais la saturation reste audible.)</p>
  {/if}

  <form class="row" onsubmit={savePreset}>
    <input type="text" bind:value={presetName} placeholder="Nom du préréglage" aria-label="Nom du préréglage" />
    <Button type="submit"><Save size={14} /> Enregistrer le préréglage</Button>
  </form>
  {#if Object.keys(custom).length}
    <ul class="presets">
      {#each Object.keys(custom) as p (p)}
        <li><button class="link" onclick={() => applyPreset(p)}>{p}</button><IconButton size="s" label="Supprimer {p}" onclick={() => deletePreset(p)}><Trash2 size={13} /></IconButton></li>
      {/each}
    </ul>
  {/if}
  <p class="dim small">Les réglages s'appliquent en direct, sans couper la lecture. Désactivé, l'égaliseur laisse passer le signal intact. Aucune courbe n'est idéale pour tout le monde : le résultat dépend du casque, des enceintes, de la musique et de vos goûts.</p>
</div>

<style>
  .block { display: flex; flex-direction: column; gap: var(--space-2); }
  h2 { font-size: calc(var(--font-size-base) * 16 / 14); margin-bottom: var(--space-1); }
  .row { display: flex; align-items: center; gap: var(--space-2); }
  .row :global(.sel), .row input { flex: 1; max-width: 420px; }
  .check { display: flex; align-items: center; gap: var(--space-2); font-weight: 600; }
  .eqhead { display: flex; align-items: center; gap: var(--space-2); margin-top: var(--space-2); }
  .eq { display: flex; gap: var(--space-2); align-items: stretch; padding: var(--space-3); background: var(--surface-2); border-radius: var(--radius-m); overflow-x: auto; }
  .eq.off { opacity: 0.55; }
  .col { display: flex; flex-direction: column; align-items: center; gap: var(--space-1); min-width: 40px; }
  .col.pre { padding-right: var(--space-3); border-right: 1px solid var(--c-border); }
  .col input[type="range"] { writing-mode: vertical-lr; direction: rtl; height: 140px; width: 24px; }
  .v, .f { font-size: calc(var(--font-size-base) * 11 / 14); font-variant-numeric: tabular-nums; }
  .f { color: var(--c-text-dim); }
  .shelves { display: grid; grid-template-columns: 1fr 1fr; gap: var(--space-4); }
  .shelf { display: flex; flex-direction: column; gap: var(--space-1); font-size: calc(var(--font-size-base) * 12 / 14); }
  .name { display: flex; align-items: center; gap: var(--space-1); }
  .notes { display: flex; flex-direction: column; }
  .eqhead { flex-wrap: wrap; }
  .small { font-size: calc(var(--font-size-base) * 12 / 14); margin: 0; }
  .warn { color: var(--on-glass-warning); }
  .presets { list-style: none; margin: 0; padding: 0; display: flex; gap: var(--space-2); flex-wrap: wrap; }
  .presets li { display: flex; align-items: center; gap: 2px; background: var(--surface-2); border-radius: var(--radius-s); padding-left: var(--space-2); }
  .link { border: 0; background: none; color: var(--c-text); cursor: pointer; padding: 0; }
</style>
