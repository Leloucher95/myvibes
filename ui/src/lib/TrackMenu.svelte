<script lang="ts" module>
  import { player, type QueueItem } from "./api";
  import { ps, queue } from "./player.svelte";
  import type { Track } from "./library.svelte";

  /** What a list says about the row under the pointer. */
  export interface MenuEntry {
    item: QueueItem;
    /** The library row, when the list has it; otherwise it is read from the library by `item.trackId`. */
    track?: Track;
    /** « Lire maintenant ». */
    play: () => void;
    /** Set for a row of the queue itself: its position there. */
    queueIndex?: number;
    /** Set in a manual playlist: takes the row out of it. */
    removeFromPlaylist?: () => void;
  }

  /** The row of the queue under the pointer: rows carry `data-queue-index`. */
  export function queueEntry(target: HTMLElement): MenuEntry | null {
    const row = target.closest<HTMLElement>("[data-queue-index]");
    const index = Number(row?.dataset.queueIndex);
    const item = row ? queue.items[index] : undefined;
    return item ? { item, queueIndex: index, play: () => player({ type: "jump", index }) } : null;
  }
</script>

<script lang="ts">
  import { ContextMenu } from "bits-ui";
  import type { Snippet } from "svelte";
  import { Heart, Play, ListPlus, ListEnd, ListX, Pencil, Trash2, Plus, ChevronRight } from "@lucide/svelte";
  import EditTrack from "./EditTrack.svelte";
  import Modal from "./ui/Modal.svelte";
  import Button from "./ui/Button.svelte";
  import { lib, libState, refreshPlaylists } from "./library.svelte";
  import { nav } from "./nav.svelte";
  import { toast } from "./toast.svelte";
  import { addedMessage, nextSlot } from "./trackMenu";

  let {
    find,
    children,
    class: klass,
  }: { find: (target: HTMLElement) => MenuEntry | null; children: Snippet; class?: string } = $props();

  let entry = $state.raw<MenuEntry | null>(null);
  let track = $state<Track | null>(null);
  // The dialogs open while the menu closes: they keep the track they are about.
  let subject = $state<Track | null>(null);
  let editOpen = $state(false);
  let newOpen = $state(false);
  let newName = $state("");

  const manual = $derived(libState.playlists.filter((p) => !p.smart));

  function onMenu(e: MouseEvent) {
    const found = e.target instanceof HTMLElement ? find(e.target) : null;
    if (!found) return e.preventDefault(); // not on a track: no menu at all
    entry = found;
    track = found.track ?? null;
    const id = found.item.trackId;
    if (!found.track && id !== null) {
      lib.track(id).then((t) => { if (entry === found) track = t; }).catch((err) => toast(String(err), "error"));
    }
  }

  async function toggleFavorite(t: Track) {
    try {
      await lib.setFavorite(t.id, !t.favorite);
      t.favorite = !t.favorite;
      if (!entry?.track) libState.version++; // read apart from the lists on screen: they reload
    } catch (err) {
      toast(String(err), "error");
    }
  }

  async function addTo(pl: { id: number; name: string }, t: Track) {
    try {
      const added = await lib.addToPlaylist(pl.id, [t.id]);
      await refreshPlaylists();
      if (added && nav.view === "playlists" && nav.playlistId === pl.id) libState.version++; // it is on screen
      toast(addedMessage(pl.name, added), added ? "success" : "info");
    } catch (err) {
      toast(String(err), "error");
    }
  }

  async function createWith(e: SubmitEvent) {
    e.preventDefault();
    if (!subject) return;
    try {
      const name = newName.trim();
      const id = await lib.createPlaylist(name);
      await addTo({ id, name }, subject);
      newOpen = false;
    } catch (err) {
      toast(String(err), "error");
    }
  }
</script>

<ContextMenu.Root>
  <ContextMenu.Trigger class={klass} oncontextmenu={onMenu}>{@render children()}</ContextMenu.Trigger>
  <ContextMenu.Portal>
    <ContextMenu.Content class="menu">
      {#if entry}
        {@const e = entry}
        {@const t = track}
        <ContextMenu.Item class="mi" onSelect={e.play}><Play size={14} /> Lire maintenant</ContextMenu.Item>
        {#if e.queueIndex === undefined}
          <ContextMenu.Item class="mi" onSelect={() => player({ type: "playNext", items: [e.item] })}><ListPlus size={14} /> Lire ensuite</ContextMenu.Item>
          <ContextMenu.Item class="mi" onSelect={() => player({ type: "append", items: [e.item] })}><ListEnd size={14} /> Ajouter à la file d'attente</ContextMenu.Item>
        {:else}
          {@const from = e.queueIndex}
          {@const current = queue.index}
          <!-- In shuffle the play order is not the order of the list: moving the row would not make it next. -->
          {#if !ps.shuffle && current !== null && from !== current}
            <ContextMenu.Item class="mi" onSelect={() => player({ type: "move", from, to: nextSlot(from, current) })}><ListPlus size={14} /> Lire ensuite</ContextMenu.Item>
          {/if}
          <ContextMenu.Item class="mi" onSelect={() => player({ type: "remove", index: from })}><ListX size={14} /> Retirer de la file d'attente</ContextMenu.Item>
        {/if}
        <ContextMenu.Separator class="sep" />
        <ContextMenu.Sub>
          <ContextMenu.SubTrigger class="mi" disabled={!t}><Plus size={14} /> Ajouter à une playlist <ChevronRight size={14} class="push" /></ContextMenu.SubTrigger>
          <!-- In its own portal: inside the parent menu, which scrolls, it was cut off at the parent's edge. -->
          <ContextMenu.Portal>
            <ContextMenu.SubContent class="menu">
              <ContextMenu.Item class="mi" onSelect={() => { subject = t; newName = ""; newOpen = true; }}><Plus size={14} /> Nouvelle playlist…</ContextMenu.Item>
              {#if manual.length}<ContextMenu.Separator class="sep" />{/if}
              {#each manual as pl (pl.id)}
                <ContextMenu.Item class="mi" onSelect={() => t && addTo(pl, t)}><span class="ellipsis">{pl.name}</span></ContextMenu.Item>
              {/each}
            </ContextMenu.SubContent>
          </ContextMenu.Portal>
        </ContextMenu.Sub>
        <ContextMenu.Item class="mi" disabled={!t} onSelect={() => t && toggleFavorite(t)}>
          <Heart size={14} fill={t?.favorite ? "currentColor" : "none"} /> {t?.favorite ? "Retirer des favoris" : "Ajouter aux favoris"}
        </ContextMenu.Item>
        <ContextMenu.Separator class="sep" />
        <ContextMenu.Item class="mi" disabled={!t} onSelect={() => { subject = t; editOpen = true; }}><Pencil size={14} /> Modifier les informations…</ContextMenu.Item>
        {#if e.removeFromPlaylist}
          <ContextMenu.Item class="mi danger" onSelect={e.removeFromPlaylist}><Trash2 size={14} /> Retirer de la playlist</ContextMenu.Item>
        {/if}
      {/if}
    </ContextMenu.Content>
  </ContextMenu.Portal>
</ContextMenu.Root>

<EditTrack bind:open={editOpen} track={subject} />

<Modal bind:open={newOpen} title="Nouvelle playlist" description={subject ? `« ${subject.title} » y sera ajouté.` : undefined}>
  <form class="new" onsubmit={createWith}>
    <input type="text" placeholder="Nom de la playlist" bind:value={newName} required aria-label="Nom de la playlist" />
    <Button type="submit" variant="primary">Créer</Button>
  </form>
</Modal>

<style>
  .new { display: flex; gap: var(--space-2); }
  .new input { flex: 1; }
</style>
