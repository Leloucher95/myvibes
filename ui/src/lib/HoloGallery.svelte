<script lang="ts" module>
  import type { Track } from "./library.svelte";

  /** What a card of the gallery stands for: a track it plays, or an album or an artist it opens. */
  export interface GalleryCard {
    kind: "track" | "album" | "artist";
    title: string;
    sub: string;
    cover: string | null;
    track?: Track;
  }
</script>

<script lang="ts">
  import { ChevronLeft, ChevronRight, Disc3, Play, UserRound } from "@lucide/svelte";
  import IconButton from "./ui/IconButton.svelte";
  import Cover from "./Cover.svelte";
  import { coverArt } from "./genCover";
  import { slotAt } from "./holo";

  // One of the two galleries behind the central frame. A fixed number of cards travel from behind
  // the frame to the edge of the screen on several planes; each one that leaves comes back with the
  // next card of the pool, so the whole pool goes by whatever its size. Decoration only in how it
  // moves: what a card shows and does comes from the library.
  let {
    side,
    cards,
    playingId,
    drift,
    fps,
    inner,
    onpick,
  }: {
    side: "left" | "right";
    cards: GalleryCard[];
    /** The library id of the track that plays, to mark its card. */
    playingId: number | null;
    /** Whether the gallery travels by itself (animations allowed); it always answers the wheel and the arrows. */
    drift: boolean;
    fps: 30 | 60;
    /** Half the width of the central frame, in pixels: cards behind it cannot be reached. */
    inner: number;
    onpick: (card: GalleryCard) => void;
  } = $props();

  const SLOTS = 11;
  /** Height, depth, size and lean of a slot: it keeps them all the way, so the planes never mix. */
  const LANES = [
    { y: -0.3, z: -30, s: 1.14, ry: 58, rz: -3, dim: 0 },
    { y: 0.12, z: -250, s: 0.84, ry: 46, rz: 2.5, dim: 0.32 },
    { y: 0.37, z: -110, s: 1, ry: 64, rz: -1.5, dim: 0.12 },
    { y: -0.07, z: -360, s: 0.72, ry: 50, rz: 2, dim: 0.44 },
    { y: 0.26, z: -460, s: 0.62, ry: 54, rz: -2, dim: 0.52 },
  ];
  const SPEED = 0.09; // slots per second while drifting
  const dir = $derived(side === "left" ? 1 : -1);
  const name = $derived(side === "left" ? "gauche" : "droite");

  let box: HTMLDivElement | undefined = $state();
  const els: HTMLButtonElement[] = [];
  // How many times each slot has gone round: decides which card of the pool it shows.
  let turns = $state<number[]>(Array(SLOTS).fill(0));
  let pos = 0;
  let vel = 0;
  let hold = false;
  const reach: boolean[] = Array(SLOTS).fill(true);
  const seen: number[] = Array(SLOTS).fill(0); // `turns`, read here without subscribing to it

  function place() {
    if (!box || !els[0]) return;
    const w = box.clientWidth;
    const h = box.clientHeight;
    const card = els[0].offsetWidth;
    for (let k = 0; k < SLOTS; k++) {
      const el = els[k];
      if (!el) continue;
      const at = slotAt(k, pos, SLOTS);
      if (at.turns !== seen[k]) turns[k] = seen[k] = at.turns; // out of sight at both ends: the card changes there
      const lane = LANES[k % LANES.length];
      const x = -card + (at.u / SLOTS) * (w + card);
      el.style.transform = `translate3d(${dir * x}px, ${lane.y * h}px, ${lane.z}px) rotateY(${dir * lane.ry}deg) rotateZ(${dir * lane.rz}deg) scale(${lane.s})`;
      // A card off the screen or behind the frame takes no focus and is not announced.
      const visible = x > -card * 0.6 && x + card * 0.5 < w - inner;
      if (visible !== reach[k]) {
        reach[k] = visible;
        el.inert = !visible;
      }
    }
  }

  // The travel: an eased speed, pushed by the wheel and the arrows, brought back to the drift (or to rest).
  $effect(() => {
    const step = 1000 / fps;
    const auto = drift;
    let raf = 0;
    let last = performance.now();
    place();
    const tick = (now: number) => {
      raf = requestAnimationFrame(tick);
      if (now - last < step - 2) return;
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      const target = auto && !hold ? SPEED : 0;
      vel += (target - vel) * Math.min(1, dt * 2.4);
      if (Math.abs(vel) < 0.002 && target === 0) return;
      pos += vel * dt;
      place();
    };
    raf = requestAnimationFrame(tick);
    const ro = new ResizeObserver(place);
    const el = box;
    if (el) ro.observe(el);
    // Not passive: the wheel scrolls the gallery, never the page behind it.
    el?.addEventListener("wheel", onWheel, { passive: false });
    return () => {
      cancelAnimationFrame(raf);
      ro.disconnect();
      el?.removeEventListener("wheel", onWheel);
    };
  });
  // The frame changed size, or the pool arrived: the cards are placed again.
  $effect(() => {
    void inner;
    void cards.length;
    place();
  });

  const push = (by: number) => (vel += by);
  function onWheel(e: WheelEvent) {
    e.preventDefault();
    push(Math.sign(e.deltaY || e.deltaX) * 1.4);
  }
  function onKey(e: KeyboardEvent) {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    push((e.key === "ArrowRight" ? 1 : -1) * dir * -1.6);
  }

  const cardOf = (k: number) => cards[slotAt.card(k, turns[k], SLOTS, cards.length)];
  const label = (c: GalleryCard) => (c.kind === "track" ? `Lire ${c.title}, ${c.sub}` : c.kind === "album" ? `Ouvrir l'album ${c.title}, ${c.sub}` : `Ouvrir l'artiste ${c.title}`);
</script>

{#if cards.length}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    class="gallery {side}"
    role="group"
    aria-label="Galerie de {name}"
    bind:this={box}
    onkeydown={onKey}
    onpointerenter={() => (hold = true)}
    onpointerleave={() => (hold = false)}
    onfocusin={() => (hold = true)}
    onfocusout={() => (hold = false)}
  >
    {#each Array(SLOTS) as _, k (k)}
      {@const c = cardOf(k)}
      <button class="card" class:playing={c.kind === "track" && c.track?.id === playingId} bind:this={els[k]} style:--dim={LANES[k % LANES.length].dim} aria-label={label(c)} title="{c.title} — {c.sub}" onclick={() => onpick(c)}>
        <span class="face">
          <Cover path={c.cover} fill alt="" {...(c.track ? coverArt(c.track) : c.kind === "album" ? coverArt({ title: "", artist: c.sub, album: c.title }) : { seed: c.title, title: c.title })} />
          {#if c.kind !== "track"}<span class="kind">{#if c.kind === "album"}<Disc3 size={14} />{:else}<UserRound size={14} />{/if}</span>{/if}
          <span class="cap">
            <span class="names"><span class="t ellipsis">{c.title}</span><span class="s ellipsis">{c.sub}</span></span>
            {#if c.kind === "track"}<Play size={16} />{/if}
          </span>
        </span>
      </button>
    {/each}
  </div>
  <div class="arrows {side}">
    <IconButton label="Galerie de {name} : reculer" onclick={() => push(-1.8)}><ChevronLeft size={18} /></IconButton>
    <IconButton label="Galerie de {name} : avancer" onclick={() => push(1.8)}><ChevronRight size={18} /></IconButton>
  </div>
{/if}

<style>
  .gallery { position: absolute; top: 14%; height: 48%; width: 50%; perspective: var(--holo-depth); }
  .gallery.left { left: 0; perspective-origin: 100% 50%; }
  .gallery.right { right: 0; perspective-origin: 0% 50%; }
  .card {
    position: absolute;
    top: 50%;
    width: var(--holo-card);
    margin-top: calc(var(--holo-card) / -2);
    padding: 0;
    border: 0;
    background: none;
    color: var(--c-text);
    font: inherit;
    cursor: pointer;
    will-change: transform;
  }
  .left .card { left: 0; }
  .right .card { right: 0; }
  .face {
    position: relative;
    display: block;
    aspect-ratio: 1;
    overflow: hidden;
    border: 1px solid var(--holo-line);
    border-radius: var(--holo-card-radius);
    background: var(--c-surface-2);
    box-shadow: var(--holo-card-shadow);
    transition: transform var(--dur-fast) cubic-bezier(0.2, 0.7, 0.2, 1), border-color var(--dur-fast) ease-out, box-shadow var(--dur-fast) ease-out;
  }
  /* The further a plane, the more of the night it takes: depth without a filter. */
  .face::after { content: ""; position: absolute; inset: 0; background: var(--c-bg); opacity: var(--dim); pointer-events: none; transition: opacity var(--dur-fast) ease-out; }
  .card:hover .face::after, .card:focus-visible .face::after { opacity: 0; }
  .card:hover .face, .card:focus-visible .face { transform: scale(1.1); border-color: var(--holo-a); box-shadow: var(--holo-card-shadow), var(--holo-halo); }
  .card:focus-visible { outline: none; }
  .card.playing .face { border-color: var(--c-text); }
  .kind { position: absolute; top: var(--space-2); left: var(--space-2); display: grid; place-items: center; width: 24px; height: 24px; border-radius: 50%; background: color-mix(in srgb, var(--c-bg) 82%, transparent); color: var(--holo-a); }
  /* Title and artist come with the pointer or the focus, over a band dark enough for the text. */
  .cap {
    position: absolute;
    inset: auto 0 0;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-2);
    background: color-mix(in srgb, var(--c-bg) 88%, transparent);
    text-align: left;
    opacity: 0;
    transition: opacity var(--dur-fast) ease-out;
  }
  .card:hover .cap, .card:focus-visible .cap, .card.playing .cap { opacity: 1; }
  .cap :global(svg) { flex: none; color: var(--holo-a); }
  .names { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .t { font-weight: 600; font-size: calc(var(--font-size-base) * 13 / 14); }
  .s { color: var(--c-text-dim); font-size: calc(var(--font-size-base) * 12 / 14); }

  .arrows { position: absolute; top: calc(62% + var(--space-2)); display: flex; gap: var(--space-1); padding: 2px; border: 1px solid var(--holo-line); border-radius: var(--radius-pill); background: color-mix(in srgb, var(--c-bg) 80%, transparent); }
  .arrows.left { left: var(--space-5); }
  .arrows.right { right: var(--space-5); }
  /* Beside the panel that stands there when the window is wide enough for the panels. */
  @media (min-width: 1180px) and (min-height: 640px) {
    .arrows.right { right: calc(var(--space-5) + var(--holo-panel) + var(--space-3)); }
  }
</style>
