<script lang="ts">
  import { X, Plus } from "@lucide/svelte";
  import Modal from "./ui/Modal.svelte";
  import Button from "./ui/Button.svelte";
  import IconButton from "./ui/IconButton.svelte";
  import { lib, refreshPlaylists, type Playlist, type Rules } from "./library.svelte";
  import { toast } from "./toast.svelte";

  let { open = $bindable(false), playlist = null, onsaved }: { open: boolean; playlist?: Playlist | null; onsaved?: (id: number) => void } = $props();

  const FIELDS = [
    { id: "artist", label: "Artiste", kind: "text" },
    { id: "album", label: "Album", kind: "text" },
    { id: "title", label: "Titre", kind: "text" },
    { id: "genre", label: "Genre", kind: "text" },
    { id: "codec", label: "Format", kind: "text" },
    { id: "year", label: "Année", kind: "num" },
    { id: "duration", label: "Durée (s)", kind: "num" },
    { id: "plays", label: "Nombre d'écoutes", kind: "num" },
    { id: "favorite", label: "Favori (1 = oui)", kind: "num" },
    { id: "added", label: "Ajouté", kind: "date" },
    { id: "lastPlayed", label: "Dernière écoute", kind: "date" },
  ] as const;
  const OPS: Record<string, { id: string; label: string }[]> = {
    text: [{ id: "contains", label: "contient" }, { id: "is", label: "est" }, { id: "not", label: "n'est pas" }],
    num: [{ id: "is", label: "=" }, { id: "gt", label: ">" }, { id: "lt", label: "<" }, { id: "not", label: "≠" }],
    date: [{ id: "inLast", label: "dans les derniers (jours)" }],
  };
  const kindOf = (f: string) => FIELDS.find((x) => x.id === f)?.kind ?? "text";

  let name = $state("");
  let rules = $state<Rules>({ match: "all", rules: [], sort: "random", limit: 100 });

  $effect(() => {
    if (open) {
      name = playlist?.name ?? "";
      rules = playlist?.smart ? structuredClone($state.snapshot(playlist.smart)) : { match: "all", rules: [{ field: "genre", op: "contains", value: "" }], sort: "random", limit: 100 };
    }
  });

  function setField(i: number, field: string) {
    const kind = kindOf(field);
    rules.rules[i] = { field, op: OPS[kind][0].id, value: kind === "text" ? "" : kind === "date" ? 30 : 0 };
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    const clean: Rules = {
      ...rules,
      rules: rules.rules.map((r) => ({ ...r, value: kindOf(r.field) === "text" ? String(r.value) : Number(r.value) })),
    };
    try {
      let id = playlist?.id;
      if (id) await lib.updatePlaylist(id, name, clean);
      else id = await lib.createPlaylist(name, clean);
      await refreshPlaylists();
      open = false;
      onsaved?.(id);
    } catch (err) {
      toast(String(err), "error");
    }
  }
</script>

<Modal bind:open title={playlist ? "Modifier la playlist intelligente" : "Nouvelle playlist intelligente"} description="Les titres se mettent à jour tout seuls selon vos règles." width={620}>
  <form onsubmit={save}>
    <label class="name">Nom <input type="text" bind:value={name} required /></label>
    <p class="line">
      Inclure les titres qui respectent
      <select bind:value={rules.match} aria-label="Type de correspondance">
        <option value="all">toutes</option>
        <option value="any">au moins une</option>
      </select>
      des règles :
    </p>
    {#each rules.rules as r, i (i)}
      <div class="rule">
        <select value={r.field} onchange={(e) => setField(i, e.currentTarget.value)} aria-label="Champ">
          {#each FIELDS as f (f.id)}<option value={f.id}>{f.label}</option>{/each}
        </select>
        <select bind:value={r.op} aria-label="Condition">
          {#each OPS[kindOf(r.field)] as o (o.id)}<option value={o.id}>{o.label}</option>{/each}
        </select>
        {#if kindOf(r.field) === "text"}
          <input type="text" bind:value={r.value} aria-label="Valeur" required />
        {:else}
          <input type="number" bind:value={r.value} aria-label="Valeur" required />
        {/if}
        <IconButton size="s" type="button" label="Supprimer la règle" onclick={() => rules.rules.splice(i, 1)}><X size={14} /></IconButton>
      </div>
    {/each}
    <div>
      <Button type="button" variant="ghost" onclick={() => rules.rules.push({ field: "artist", op: "contains", value: "" })}><Plus size={14} /> Ajouter une règle</Button>
    </div>
    <div class="line">
      Trier par
      <select bind:value={rules.sort} aria-label="Tri">
        <option value="random">hasard</option>
        <option value="added">ajout récent</option>
        <option value="plays">plus écoutés</option>
        <option value="title">titre</option>
        <option value="artist">artiste</option>
        <option value="year">année</option>
      </select>
      limiter à <input class="lim" type="number" min="1" max="10000" bind:value={rules.limit} aria-label="Nombre maximum de titres" /> titres
    </div>
    <div class="actions">
      <Button type="button" variant="ghost" onclick={() => (open = false)}>Annuler</Button>
      <Button type="submit" variant="primary">Enregistrer</Button>
    </div>
  </form>
</Modal>

<style>
  form { display: flex; flex-direction: column; gap: var(--space-3); }
  .name { display: flex; flex-direction: column; gap: var(--space-1); font-size: 12px; color: var(--c-text-dim); }
  .line { display: flex; align-items: center; gap: var(--space-2); flex-wrap: wrap; margin: 0; }
  .rule { display: grid; grid-template-columns: 160px 170px 1fr auto; gap: var(--space-2); align-items: center; }
  .lim { width: 90px; }
  .actions { display: flex; justify-content: flex-end; gap: var(--space-2); }
</style>
