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

  /** A card that stands for several tracks (an album, an artist, a genre): they are read when the menu opens. */
  export interface GroupEntry {
    load: () => Promise<Track[]>;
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
  import { lib, libState, refreshPlaylists, toItem } from "./library.svelte";
  import { nav } from "./nav.svelte";
  import { toast } from "./toast.svelte";
  import { addedMessage, nextSlot } from "./trackMenu";

  let {
    find,
    children,
    class: klass,
  }: { find: (target: HTMLElement) => MenuEntry | GroupEntry | null; children: Snippet; class?: string } = $props();

  let entry = $state.raw<MenuEntry | GroupEntry | null>(null);
  // What the playlist and favourite items act on: the row's track, or every track of the card.
  let tracks = $state<Track[]>([]);
  // The dialogs open while the menu closes: they keep the tracks they are about.
  let subject = $state<Track[]>([]);
  let editOpen = $state(false);
  let newOpen = $state(false);
  let newName = $state("");

  const manual = $derived(libState.playlists.filter((p) => !p.smart));
  const isGroup = (e: MenuEntry | GroupEntry): e is GroupEntry => "load" in e;

  function onMenu(e: MouseEvent) {
    const found = e.target instanceof HTMLElement ? find(e.target) : null;
    if (!found) return e.preventDefault(); // not on a track: no menu at all
    entry = found;
    const known = isGroup(found) ? undefined : found.track;
    tracks = known ? [known] : [];
    if (known) return;
    const id = isGroup(found) ? null : found.item.trackId;
    const read = isGroup(found) ? found.load() : id !== null ? lib.track(id).then((t) => (t ? [t] : [])) : null;
    read?.then((l) => { if (entry === found) tracks = l; }).catch((err) => toast(String(err), "error"));
  }

  async function toggleFavorite(list: Track[]) {
    const from = entry;
    const on = !list.every((t) => t.favorite);
    const changed = list.filter((t) => t.favorite !== on);
    try {
      // shortcut: one call per track, fine for an album; a batch command if whole genres get slow.
      await Promise.all(changed.map((t) => lib.setFavorite(t.id, on)));
      for (const t of changed) t.favorite = on;
      if (!from || isGroup(from) || !from.track) libState.version++; // read apart from the lists on screen: they reload
      if (from && isGroup(from)) toast(`${changed.length} titre(s) ${on ? "ajouté(s) aux" : "retiré(s) des"} favoris.`, "success");
    } catch (err) {
      toast(String(err), "error");
    }
  }

  async function addTo(pl: { id: number; name: string }, list: Track[]) {
    try {
      const added = await lib.addToPlaylist(pl.id, list.map((t) => t.id));
      await refreshPlaylists();
      if (added && nav.view === "playlists" && nav.playlistId === pl.id) libState.version++; // it is on screen
      toast(addedMessage(pl.name, added, list.length), added ? "success" : "info");
    } catch (err) {
      toast(String(err), "error");
    }
  }

  async function createWith(e: SubmitEvent) {
    e.preventDefault();
    if (!subject.length) return;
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
        {@const e = isGroup(entry) ? null : entry}
        {@const list = tracks}
        {@const items = e ? [e.item] : list.filter((t) => !t.missing).map(toItem)}
        <ContextMenu.Item class="mi" disabled={!items.length} onSelect={e ? e.play : () => player({ type: "setQueue", items, start: 0, play: true })}><Play size={14} /> Lire maintenant</ContextMenu.Item>
        {#if e?.queueIndex === undefined}
          <ContextMenu.Item class="mi" disabled={!items.length} onSelect={() => player({ type: "playNext", items })}><ListPlus size={14} /> Lire ensuite</ContextMenu.Item>
          <ContextMenu.Item class="mi" disabled={!items.length} onSelect={() => player({ type: "append", items })}><ListEnd size={14} /> Ajouter à la file d'attente</ContextMenu.Item>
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
          <ContextMenu.SubTrigger class="mi" disabled={!list.length}><Plus size={14} /> Ajouter à une playlist <ChevronRight size={14} class="push" /></ContextMenu.SubTrigger>
          <!-- In its own portal: inside the parent menu, which scrolls, it was cut off at the parent's edge. -->
          <ContextMenu.Portal>
            <ContextMenu.SubContent class="menu">
              <ContextMenu.Item class="mi" onSelect={() => { subject = list; newName = ""; newOpen = true; }}><Plus size={14} /> Nouvelle playlist…</ContextMenu.Item>
              {#if manual.length}<ContextMenu.Separator class="sep" />{/if}
              {#each manual as pl (pl.id)}
                <ContextMenu.Item class="mi" onSelect={() => addTo(pl, list)}><span class="ellipsis">{pl.name}</span></ContextMenu.Item>
              {/each}
            </ContextMenu.SubContent>
          </ContextMenu.Portal>
        </ContextMenu.Sub>
        {@const allFav = list.length > 0 && list.every((t) => t.favorite)}
        <ContextMenu.Item class="mi" disabled={!list.length} onSelect={() => toggleFavorite(list)}>
          <Heart size={14} fill={allFav ? "currentColor" : "none"} /> {allFav ? "Retirer des favoris" : "Ajouter aux favoris"}
        </ContextMenu.Item>
        {#if e}
          <ContextMenu.Separator class="sep" />
          <ContextMenu.Item class="mi" disabled={!list.length} onSelect={() => { subject = list; editOpen = true; }}><Pencil size={14} /> Modifier les informations…</ContextMenu.Item>
          {#if e.removeFromPlaylist}
            <ContextMenu.Item class="mi danger" onSelect={e.removeFromPlaylist}><Trash2 size={14} /> Retirer de la playlist</ContextMenu.Item>
          {/if}
        {/if}
      {/if}
    </ContextMenu.Content>
  </ContextMenu.Portal>
</ContextMenu.Root>

<EditTrack bind:open={editOpen} track={subject[0] ?? null} />

<Modal
  bind:open={newOpen}
  title="Nouvelle playlist"
  description={subject.length === 1 ? `« ${subject[0].title} » y sera ajouté.` : subject.length ? `${subject.length} titres y seront ajoutés.` : undefined}
>
  <form class="new" onsubmit={createWith}>
    <input type="text" placeholder="Nom de la playlist" bind:value={newName} required aria-label="Nom de la playlist" />
    <Button type="submit" variant="primary">Créer</Button>
  </form>
</Modal>

<style>
  .new { display: flex; gap: var(--space-2); }
  .new input { flex: 1; }
</style>
