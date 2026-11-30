<script lang="ts">
  import { Command, Dialog } from "bits-ui";
  import { player } from "./api";
  import { ps } from "./player.svelte";
  import { go, type View } from "./nav.svelte";
  import { ui } from "./uiState.svelte";
  import { look, setTheme, setProfile, PROFILES } from "./appearance.svelte";
  import { layoutState, allLayouts, selectLayout } from "./layout.svelte";
  import { libState, lib } from "./library.svelte";
  import { updateYtdlp } from "./downloads.svelte";
  import { checkUpdates } from "./updates.svelte";
  import { tick } from "svelte";
  import { sceneState, setScene } from "./scene.svelte";
  import { comboState, applyCombo } from "./combos.svelte";
  import { openImmersive } from "./immersive.svelte";

  let { open = $bindable(false) }: { open: boolean } = $props();

  interface Action { id: string; label: string; group: string; keywords?: string[]; run: () => void }

  // Settings are searchable by what they do, not only by where they are.
  const settings: [string, string, string[]][] = [
    ["appearance", "Réglages › Apparence : thème, fond animé, performances", ["theme", "couleur", "fond", "video", "animation", "eco", "flou", "police"]],
    ["background", "Réglages › Arrière-plan : scène, vidéo, préréglages", ["fond", "video", "scene", "wallpaper", "preset", "combinaison", "flou", "animation", "bibliotheque", "pixabay", "licence", "nature", "paysage"]],
    ["typography", "Réglages › Typographie : polices, taille, épaisseur", ["police", "font", "texte", "taille", "paroles", "titres", "interligne", "espacement"]],
    ["audio", "Réglages › Audio : égaliseur, sortie, préamplification", ["eq", "egaliseur", "basses", "aigus", "casque", "enceinte", "sortie", "peripherique"]],
    ["visualizer", "Réglages › Visualiseur : style, intensité, couleurs", ["visualiseur", "barres", "onde", "spectre", "vumetre", "particules", "animation"]],
    ["help", "Réglages › Explications : niveau débutant, intermédiaire, avancé", ["aide", "explication", "debutant", "avance", "info"]],
    ["folders", "Réglages › Dossiers de musique et doublons", ["dossier", "bibliotheque", "scan", "analyser", "doublons"]],
    ["downloads", "Réglages › Téléchargements : destination, seuil de qualité, yt-dlp", ["telechargement", "qualite", "seuil", "destination", "yt-dlp", "soundcloud", "8d"]],
    ["about", "Réglages › À propos et mises à jour de Myvibes", ["version", "mise a jour", "update", "donnees", "portable"]],
  ];

  async function openSetting(anchor: string) {
    go("settings");
    await tick();
    requestAnimationFrame(() => {
      const el = document.getElementById(`set-${anchor}`);
      el?.scrollIntoView({ block: "start", behavior: "smooth" });
      el?.classList.add("flash");
      setTimeout(() => el?.classList.remove("flash"), 1500);
    });
  }

  const views: [View, string][] = [["home", "Accueil"], ["library", "Bibliothèque"], ["playlists", "Playlists"], ["favorites", "Favoris"], ["downloads", "Téléchargements"], ["settings", "Réglages"]];

  // Every action of the app is reachable from here (cahier des charges : contrôle entier au clavier).
  const actions = $derived<Action[]>([
    { id: "toggle", group: "Lecture", label: ps.status === "playing" ? "Pause" : "Lecture", keywords: ["play", "pause", "espace"], run: () => player({ type: "toggle" }) },
    { id: "next", group: "Lecture", label: "Morceau suivant", run: () => player({ type: "next" }) },
    { id: "prev", group: "Lecture", label: "Morceau précédent", run: () => player({ type: "prev" }) },
    { id: "shuffle", group: "Lecture", label: ps.shuffle ? "Désactiver l'aléatoire" : "Activer l'aléatoire", run: () => player({ type: "shuffle", on: !ps.shuffle }) },
    { id: "repeat", group: "Lecture", label: "Changer le mode de répétition", run: () => player({ type: "repeat", mode: ({ off: "all", all: "one", one: "off" } as const)[ps.repeat] }) },
    { id: "mute", group: "Lecture", label: ps.muted ? "Réactiver le son" : "Couper le son", run: () => player({ type: "mute", muted: !ps.muted }) },
    { id: "queue", group: "Lecture", label: "Afficher la file d'attente", run: () => { ui.queueOpen = !ui.queueOpen; if (ui.queueOpen) ui.lyricsOpen = false; } },
    { id: "perf", group: "Réglages", label: "Afficher les mesures de performance (Ctrl+Maj+M)", keywords: ["fps", "cpu", "memoire", "ram", "processeur", "performance"], run: () => (ui.perfOpen = !ui.perfOpen) },
    { id: "immersive", group: "Lecture", label: "Mode immersif (F11)", keywords: ["plein ecran", "cinema", "fullscreen", "immersion", "paroles"], run: () => openImmersive() },
    { id: "lyrics", group: "Lecture", label: "Afficher les paroles", keywords: ["paroles", "lyrics", "karaoke", "lrc"], run: () => { ui.lyricsOpen = true; ui.queueOpen = false; } },
    { id: "mini", group: "Lecture", label: "Ouvrir le mini-lecteur", run: () => ui.openMini() },
    ...settings.map(([anchor, label, keywords]) => ({ id: `set-${anchor}`, group: "Réglages", label, keywords, run: () => openSetting(anchor) })),
    { id: "scan", group: "Réglages", label: "Analyser la bibliothèque maintenant", keywords: ["scan", "rafraichir", "dossiers"], run: () => lib.scan() },
    { id: "ytdlp", group: "Réglages", label: "Mettre à jour yt-dlp", keywords: ["yt-dlp", "youtube", "403", "telechargement"], run: () => updateYtdlp() },
    { id: "app-update", group: "Réglages", label: "Rechercher une mise à jour de Myvibes", keywords: ["update", "version", "mise a jour"], run: () => checkUpdates(true) },
    ...views.map(([v, label]) => ({ id: `go-${v}`, group: "Aller à", label, run: () => go(v) })),
    ...libState.playlists.map((p) => ({ id: `pl-${p.id}`, group: "Playlists", label: p.name, keywords: ["playlist"], run: () => go("playlists", p.id) })),
    { id: "edit-layout", group: "Disposition", label: "Modifier la disposition de l'accueil", run: () => { go("home"); layoutState.editing = true; } },
    ...allLayouts().map((l) => ({ id: `layout-${l.name}`, group: "Disposition", label: `Disposition : ${l.name}`, run: () => { go("home"); selectLayout(l.name); } })),
    { id: "theme-default", group: "Thèmes", label: "Thème : Par défaut", run: () => setTheme("") },
    ...look.themes.map((t) => ({ id: `theme-${t.id}`, group: "Thèmes", label: `Thème : ${t.name}`, keywords: ["thème", "couleurs"], run: () => setTheme(t.id) })),
    { id: "bg-theme", group: "Arrière-plan", label: "Arrière-plan : celui du thème", keywords: ["fond"], run: () => setScene({ kind: "theme" }) },
    ...sceneState.scenes.map((s) => ({ id: `bg-${s.id}`, group: "Arrière-plan", label: `Arrière-plan : ${s.name}`, keywords: ["fond", "scene"], run: () => setScene({ kind: "file", sceneId: s.id }) })),
    ...comboState.list.map((c) => ({ id: `combo-${c.name}`, group: "Arrière-plan", label: `Préréglage : ${c.name}`, keywords: ["combinaison", "preset"], run: () => applyCombo(c) })),
    ...PROFILES.map((p) => ({ id: `pf-${p.id}`, group: "Performance", label: `Profil : ${p.label}`, run: () => setProfile(p.id) })),
  ]);

  const groups = $derived([...new Set(actions.map((a) => a.group))]);

  function run(a: Action) {
    open = false;
    a.run();
  }
</script>

<Dialog.Root bind:open>
  <Dialog.Portal>
    <Dialog.Overlay class="modal-overlay" />
    <Dialog.Content class="palette" aria-label="Palette de commandes">
      <Command.Root loop>
        <Command.Input class="pinput" placeholder="Que voulez-vous faire ? (lecture, thème, aller à…)" />
        <Command.List class="plist">
          <Command.Viewport>
            <Command.Empty class="pempty">Aucune commande.</Command.Empty>
            {#each groups as g (g)}
              <Command.Group>
                <Command.GroupHeading class="pgroup">{g}</Command.GroupHeading>
                <Command.GroupItems>
                  {#each actions.filter((a) => a.group === g) as a (a.id)}
                    <Command.Item class="pitem" value={a.label} keywords={a.keywords} onSelect={() => run(a)}>{a.label}</Command.Item>
                  {/each}
                </Command.GroupItems>
              </Command.Group>
            {/each}
          </Command.Viewport>
        </Command.List>
      </Command.Root>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>

<style>
  :global(.palette) {
    position: fixed;
    left: 50%;
    top: 14vh;
    transform: translateX(-50%);
    width: min(560px, calc(100vw - 48px));
    z-index: 51;
    background: color-mix(in srgb, var(--c-surface) var(--raised), transparent);
    backdrop-filter: var(--backdrop);
    border: 1px solid var(--c-border);
    border-radius: var(--radius-l);
    box-shadow: var(--shadow), var(--edge);
    overflow: hidden;
  }
  :global(.pinput) { width: 100%; border: 0 !important; border-bottom: 1px solid var(--c-border) !important; border-radius: 0 !important; background: transparent !important; padding: var(--space-4) !important; font-size: calc(var(--font-size-base) * 15 / 14); }
  :global(.plist) { max-height: 50vh; overflow: auto; padding: var(--space-2); }
  :global(.pgroup) { font-size: calc(var(--font-size-base) * 11 / 14); text-transform: uppercase; letter-spacing: 0.06em; color: var(--c-text-dim); padding: var(--space-2) var(--space-3) var(--space-1); }
  :global(.pitem) { padding: var(--space-2) var(--space-3); border-radius: var(--radius-s); cursor: pointer; }
  :global(.pitem[data-selected]) { background: var(--c-accent); color: var(--c-accent-text); }
  :global(.pempty) { padding: var(--space-4); color: var(--c-text-dim); }
</style>
