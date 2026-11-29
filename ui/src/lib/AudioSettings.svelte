<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { Save, Trash2, RotateCcw } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import IconButton from "./ui/IconButton.svelte";
  import { player, getSetting, setSetting } from "./api";
  import { ps } from "./player.svelte";
  import { toast } from "./toast.svelte";

  interface Band { freq: number; gain: number; q: number }
  interface Eq { enabled: boolean; preamp: number; bass: number; treble: number; bands: Band[] }

  const FREQS: Record<string, number[]> = {
    "10": [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000],
    "5": [60, 250, 1000, 4000, 12000],
  };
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
  let eq = $state<Eq>({ enabled: false, preamp: 0, bass: 0, treble: 0, bands: FREQS["10"].map((freq) => ({ freq, gain: 0, q: 1.1 })) });
  let custom = $state<Record<string, Eq>>({});
  let devices = $state<string[]>([]);
  let defaultDevice = $state<string | null>(null);
  let device = $state("");
  let presetName = $state("");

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
    <select value={device} onchange={(e) => setDevice(e.currentTarget.value)}>
      <option value="">Périphérique par défaut de Windows{defaultDevice ? ` (${defaultDevice})` : ""}</option>
      {#each devices as d (d)}<option value={d}>{d}</option>{/each}
    </select>
  </label>
  {#if !ps.deviceOk}<p class="warn small">Aucune sortie audio disponible : branchez un casque ou des haut-parleurs.</p>{/if}

  <div class="eqhead">
    <label class="check"><input type="checkbox" bind:checked={eq.enabled} onchange={push} /> Égaliseur</label>
    <select aria-label="Nombre de bandes" value={layout} onchange={(e) => setLayout(e.currentTarget.value as "10" | "5")}>
      <option value="10">10 bandes</option>
      <option value="5">5 bandes</option>
    </select>
    <select aria-label="Préréglage" value="" onchange={(e) => { if (e.currentTarget.value) applyPreset(e.currentTarget.value); e.currentTarget.value = ""; }}>
      <option value="">Préréglages…</option>
      {#each Object.keys(PRESETS) as p (p)}<option value={p}>{p}</option>{/each}
      {#each Object.keys(custom) as p (p)}<option value={p}>★ {p}</option>{/each}
    </select>
    <IconButton label="Remettre à plat" onclick={() => applyPreset("Plat")}><RotateCcw size={14} /></IconButton>
  </div>

  <div class="eq" class:off={!eq.enabled}>
    <div class="col pre">
      <span class="v">{eq.preamp > 0 ? "+" : ""}{eq.preamp.toFixed(1)}</span>
      <input type="range" min="-24" max="12" step="0.5" bind:value={eq.preamp} oninput={push} aria-label="Préamplification en décibels" />
      <span class="f">Préampli</span>
    </div>
    {#each eq.bands as b, i (b.freq)}
      <div class="col">
        <span class="v">{b.gain > 0 ? "+" : ""}{b.gain.toFixed(1)}</span>
        <input type="range" min="-15" max="15" step="0.5" bind:value={eq.bands[i].gain} oninput={push} aria-label="Bande {label(b.freq)} hertz, en décibels" />
        <span class="f">{label(b.freq)}</span>
      </div>
    {/each}
  </div>
  <div class="shelves">
    <label>Basses (100 Hz) <span class="dim">{eq.bass > 0 ? "+" : ""}{eq.bass.toFixed(1)} dB</span>
      <input type="range" min="-15" max="15" step="0.5" bind:value={eq.bass} oninput={push} />
    </label>
    <label>Aigus (8 kHz) <span class="dim">{eq.treble > 0 ? "+" : ""}{eq.treble.toFixed(1)} dB</span>
      <input type="range" min="-15" max="15" step="0.5" bind:value={eq.treble} oninput={push} />
    </label>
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
  <p class="dim small">Les réglages s'appliquent en direct, sans couper la lecture. Désactivé, l'égaliseur laisse passer le signal intact.</p>
</div>

<style>
  .block { display: flex; flex-direction: column; gap: var(--space-2); }
  h2 { font-size: 16px; margin-bottom: var(--space-1); }
  .row { display: flex; align-items: center; gap: var(--space-2); }
  .row select, .row input { flex: 1; max-width: 420px; }
  .check { display: flex; align-items: center; gap: var(--space-2); font-weight: 600; }
  .eqhead { display: flex; align-items: center; gap: var(--space-2); margin-top: var(--space-2); }
  .eq { display: flex; gap: var(--space-2); align-items: stretch; padding: var(--space-3); background: var(--surface-2); border-radius: var(--radius-m); overflow-x: auto; }
  .eq.off { opacity: 0.55; }
  .col { display: flex; flex-direction: column; align-items: center; gap: var(--space-1); min-width: 40px; }
  .col.pre { padding-right: var(--space-3); border-right: 1px solid var(--c-border); }
  .col input[type="range"] { writing-mode: vertical-lr; direction: rtl; height: 140px; width: 24px; }
  .v, .f { font-size: 11px; font-variant-numeric: tabular-nums; }
  .f { color: var(--c-text-dim); }
  .shelves { display: grid; grid-template-columns: 1fr 1fr; gap: var(--space-4); }
  .shelves label { display: flex; flex-direction: column; gap: var(--space-1); font-size: 12px; }
  .small { font-size: 12px; margin: 0; }
  .warn { color: var(--c-warning); }
  .presets { list-style: none; margin: 0; padding: 0; display: flex; gap: var(--space-2); flex-wrap: wrap; }
  .presets li { display: flex; align-items: center; gap: 2px; background: var(--surface-2); border-radius: var(--radius-s); padding-left: var(--space-2); }
  .link { border: 0; background: none; color: var(--c-text); cursor: pointer; padding: 0; }
</style>
