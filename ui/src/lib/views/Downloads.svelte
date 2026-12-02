<script lang="ts">
  import { Search, Download, Pause, Play, X, RotateCcw, Trash2, ChevronUp, ChevronDown, Wrench, ShieldAlert, ListPlus, RefreshCw } from "@lucide/svelte";
  import Button from "../ui/Button.svelte";
  import Select from "../ui/Select.svelte";
  import IconButton from "../ui/IconButton.svelte";
  import Modal from "../ui/Modal.svelte";
  import { dl, dlState, dlPrefs, loadPrefs, savePref, refreshTools, updateYtdlp, needsYtdlpUpdate, MODES, STATUS_LABEL, chosen, type Analysis, type Mode, type Version, type Job } from "../downloads.svelte";
  import { formatBytes, formatTime, timeAgo } from "../format";
  import { progressLine, queueSummary } from "../dlText";
  import { toast } from "../toast.svelte";

  let query = $state("");
  let mode = $state<Mode>("immersion");
  let busy = $state(false);
  let analysis = $state<Analysis | null>(null);
  let error = $state("");
  let wholePlaylist = $state(false);
  const tools = $derived(dlState.tools);
  let batchOpen = $state(false);
  let batchText = $state("");

  const isUrl = $derived(/^https?:\/\//i.test(query.trim()));
  const hasList = $derived(isUrl && /[?&]list=/.test(query));
  const active = $derived(dlState.jobs.filter((j) => !["done", "skipped", "failed", "canceled"].includes(j.status)));
  const history = $derived(dlState.jobs.filter((j) => ["done", "skipped", "failed", "canceled"].includes(j.status)));

  loadPrefs();
  refreshTools();

  async function updateAndRetry(j: Job) {
    if (await updateYtdlp()) await dl.action(j.id, "retry");
  }

  async function install() {
    try {
      await dl.installTools();
      toast("Outils installés et vérifiés (SHA-256).", "success");
    } catch (e) {
      toast(String(e), "error", 10000);
    } finally {
      dlState.toolsProgress = null;
      refreshTools();
    }
  }

  async function search(e: SubmitEvent) {
    e.preventDefault();
    error = "";
    analysis = null;
    if (hasList && wholePlaylist) {
      try {
        const ids = await dl.enqueue({ input: query.trim(), mode, wholePlaylist: true });
        toast(`${ids.length} morceau(x) ajouté(s) à la file.`, "success");
      } catch (err) {
        error = String(err);
      }
      return;
    }
    busy = true;
    dlState.analysisStep = "";
    try {
      analysis = await dl.search(query, mode);
      const best = analysis.best !== null ? analysis.versions[analysis.best] : null;
      if (best && mode !== "manuel" && dlPrefs.autoStart) await enqueue(best);
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
    }
  }

  async function enqueue(v: Version) {
    try {
      await dl.enqueue({ input: v.url, mode, version: $state.snapshot(v) as Version });
      toast(`Ajouté à la file : ${v.meta.artist} — ${v.meta.title}`, "success");
    } catch (err) {
      toast(String(err), "error");
    }
  }

  async function runBatch(e: SubmitEvent) {
    e.preventDefault();
    const lines = batchText.split(/\r?\n/).map((l) => l.trim()).filter((l) => l && !l.startsWith("#"));
    for (const input of lines) await dl.enqueue({ input, mode: mode === "manuel" ? "immersion" : mode });
    toast(`${lines.length} entrée(s) ajoutée(s) à la file.`, "success");
    batchOpen = false;
    batchText = "";
  }

  const busyJob = (j: Job) => ["analyzing", "downloading", "verifying"].includes(j.status);
</script>

<section class="dl">
  <header>
    <h1>Téléchargements</h1>
    <Button variant="ghost" onclick={() => (batchOpen = true)}><ListPlus size={16} /> Lot</Button>
  </header>

  {#if dlPrefs.loaded && !dlPrefs.warningAccepted}
    <div class="warning" role="alert">
      <ShieldAlert size={20} />
      <div>
        <strong>Usage personnel uniquement.</strong>
        <p>
          Ne téléchargez que des contenus que vous avez le droit de copier. Le téléchargement depuis YouTube et d'autres plateformes peut être
          contraire à leurs conditions d'utilisation : vous en êtes responsable. Myvibes ne contourne aucune protection (DRM, connexion,
          abonnement, restriction d'âge) et n'utilise aucun compte.
        </p>
        <Button variant="primary" onclick={() => savePref("warningAccepted", true)}>J'ai compris</Button>
      </div>
    </div>
  {/if}

  {#if tools && !tools.ready}
    <div class="warning tools">
      <Wrench size={20} />
      <div>
        <strong>Outils de téléchargement manquants</strong>
        <p>
          yt-dlp {tools.ytdlp ? "✓" : "✗"} · FFmpeg {tools.ffmpeg ? "✓" : "✗"} · FFprobe {tools.ffprobe ? "✓" : "✗"}. Myvibes peut les installer depuis leurs
          pages officielles, en vérifiant leurs empreintes SHA-256.
        </p>
        {#if dlState.toolsProgress}
          <p class="dim">{dlState.toolsProgress.what} : {formatBytes(dlState.toolsProgress.done) || "0 Ko"}{formatBytes(dlState.toolsProgress.total) ? ` / ${formatBytes(dlState.toolsProgress.total)}` : ""}</p>
        {/if}
        <Button variant="primary" disabled={tools.installing || dlState.toolsProgress !== null} onclick={install}>Installer les outils</Button>
      </div>
    </div>
  {/if}

  {#if tools?.ytdlp}
    <!-- Platforms change often and an old yt-dlp then fails (403, anti-bot): keep the update one click away. -->
    <div class="toolbar small dim" role="status">
      <span>
        yt-dlp {tools.ytdlp}{tools.ownCopy ? "" : " (système)"}
        {#if tools.updating}· mise à jour en cours…{:else if tools.checkedAt}· vérifié {timeAgo(tools.checkedAt)}{/if}
      </span>
      <Button variant="ghost" disabled={tools.updating} onclick={updateYtdlp}><RefreshCw size={14} /> Mettre à jour yt-dlp</Button>
    </div>
  {/if}

  <form class="search" onsubmit={search}>
    <label class="q">
      <Search size={16} aria-hidden="true" />
      <input type="search" bind:value={query} placeholder="Artiste - Titre, ou lien http(s)" aria-label="Morceau ou lien à télécharger" required />
    </label>
    <Select bind:value={mode} label="Mode de qualité" title={MODES.find((m) => m.id === mode)?.help} options={MODES.map((m) => ({ value: m.id, label: m.label }))} />
    <Button type="submit" variant="primary" disabled={busy || !dlPrefs.warningAccepted}>{busy ? "Analyse…" : hasList && wholePlaylist ? "Ajouter la playlist" : "Rechercher"}</Button>
  </form>
  <p class="help dim">{MODES.find((m) => m.id === mode)?.help}. Seuil minimal : {dlPrefs.floor === "0" ? "aucun" : dlPrefs.floor === "2" ? "qualité standard" : dlPrefs.floor === "3" ? "sans perte" : "Hi-Res"} (Réglages).</p>
  {#if hasList}
    <label class="check"><input type="checkbox" bind:checked={wholePlaylist} /> Ce lien contient une playlist : tout télécharger</label>
  {/if}

  {#if busy}<p class="dim" role="status">{dlState.analysisStep || "Recherche…"}</p>{/if}
  {#if error}<p class="err" role="alert">{error}</p>{/if}

  {#if analysis}
    <div class="analysis">
      <p class="reason"><strong>{analysis.best !== null ? "Retenu" : "Aucun téléchargement"}</strong> — {analysis.reason}</p>
      <ul class="versions">
        {#each analysis.versions as v, i (v.url + i)}
          {@const f = chosen(v)}
          <li class:best={i === analysis.best} class:off={!v.eligible}>
            <div class="vmeta">
              <span class="vt ellipsis">{v.meta.artist} — {v.meta.title}</span>
              <span class="dim small ellipsis">{v.source} · {v.title} · {formatTime(v.duration)}</span>
              <span class="fmt">{f?.label}</span>
              {#if v.remark}<span class="dim small">{v.remark}</span>{/if}
              {#if v.excluded}<span class="excl small">{v.excluded}</span>{/if}
              <details class="why small">
                <summary>Pourquoi cette version ?</summary>
                <dl>
                  <dt>Annoncé par la source</dt>
                  <dd>{[...v.claims, ...v.declared].join(" · ") || "rien de particulier"}{v.flags.length ? ` · repéré : ${v.flags.join(", ")}` : ""}</dd>
                  <dt>Mesuré dans le flux</dt>
                  <dd>{f ? `${f.label}${f.lossless ? " · sans perte" : ""}${f.original ? " · flux d'origine" : ""}` : "aucun format exploitable"}</dd>
                  <dt>Verdict</dt>
                  <dd>{v.excluded ?? (v.eligible ? (i === analysis.best ? "retenue (meilleur score parmi les versions admises)" : "admise, moins bien classée") : "non admise")}</dd>
                </dl>
                <p class="dim">Seul le flux lu par yt-dlp fait foi : un « Hi-Res », « 8D » ou « Atmos » dans un titre n'est jamais pris pour une preuve. Après téléchargement, FFprobe vérifie à nouveau le fichier.</p>
              </details>
            </div>
            <Button variant={i === analysis.best ? "primary" : "default"} disabled={!v.eligible} onclick={() => enqueue(v)}><Download size={14} /> Télécharger</Button>
          </li>
        {/each}
      </ul>
    </div>
  {/if}

  <h2>File ({active.length})</h2>
  <p class="dim" role="status">{queueSummary(active, Number(dlPrefs.parallel) || 1)}</p>
  <ul class="jobs">
    {#each active as j (j.id)}
      <li>
        <div class="jmeta">
          <span class="vt ellipsis">{j.artist && j.title ? `${j.artist} — ${j.title}` : j.input}</span>
          <span class="dim small">{progressLine(j)}</span>
          {#if j.status === "downloading" || j.status === "verifying"}
            <div class="bar" role="progressbar" aria-valuenow={Math.round(j.progress)} aria-valuemin="0" aria-valuemax="100" aria-label="Progression">
              <span style:width="{j.progress}%"></span>
            </div>
          {/if}
        </div>
        <div class="acts">
          <IconButton size="s" label="Priorité plus haute" onclick={() => dl.action(j.id, "up")}><ChevronUp size={14} /></IconButton>
          <IconButton size="s" label="Priorité plus basse" onclick={() => dl.action(j.id, "down")}><ChevronDown size={14} /></IconButton>
          {#if j.status === "paused"}
            <IconButton size="s" label="Reprendre" onclick={() => dl.action(j.id, "resume")}><Play size={14} /></IconButton>
          {:else if busyJob(j) || j.status === "queued"}
            <IconButton size="s" label="Mettre en pause" onclick={() => dl.action(j.id, "pause")}><Pause size={14} /></IconButton>
          {/if}
          <IconButton size="s" label="Annuler" onclick={() => dl.action(j.id, "cancel")}><X size={14} /></IconButton>
        </div>
      </li>
    {/each}
  </ul>

  {#if history.length}
    <div class="histhead">
      <h2>Historique</h2>
      <Button variant="ghost" onclick={() => dl.clearFinished()}><Trash2 size={14} /> Vider</Button>
    </div>
    <ul class="jobs">
      {#each history as j (j.id)}
        <li class={j.status}>
          <div class="jmeta">
            <span class="vt ellipsis">{j.artist && j.title ? `${j.artist} — ${j.title}` : j.input}</span>
            <span class="small"><b>{STATUS_LABEL[j.status]}</b>{j.format ? ` · ${j.format}` : ""}{j.status === "done" && formatBytes(j.size) ? ` · ${formatBytes(j.size)}` : ""}{j.finishedAt ? ` · ${timeAgo(j.finishedAt)}` : ""}</span>
            {#if j.error}<span class="small err">{j.error}</span>{/if}
            {#if needsYtdlpUpdate(j)}
              <div><Button disabled={tools?.updating} onclick={() => updateAndRetry(j)}><RefreshCw size={14} /> Mettre à jour yt-dlp et réessayer</Button></div>
            {/if}
            {#if j.note}<span class="small dim">{j.note}</span>{/if}
            {#if j.path}<span class="small dim ellipsis" title={j.path}>{j.path}</span>{/if}
          </div>
          <div class="acts">
            {#if j.status !== "done"}<IconButton size="s" label="Réessayer" onclick={() => dl.action(j.id, "retry")}><RotateCcw size={14} /></IconButton>{/if}
            <IconButton size="s" label="Retirer de l'historique" onclick={() => dl.action(j.id, "remove")}><Trash2 size={14} /></IconButton>
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<Modal bind:open={batchOpen} title="Téléchargement par lot" description="Une entrée par ligne (titre ou lien). Les lignes commençant par # sont ignorées. Chaque entrée est analysée puis téléchargée si elle atteint votre seuil." width={560}>
  <form class="batch" onsubmit={runBatch}>
    <textarea rows="10" bind:value={batchText} aria-label="Entrées du lot" placeholder={"Daft Punk - Get Lucky\nhttps://soundcloud.com/..."}></textarea>
    <div class="row">
      <Button type="button" variant="ghost" onclick={() => (batchOpen = false)}>Annuler</Button>
      <Button type="submit" variant="primary" disabled={!dlPrefs.warningAccepted}>Ajouter à la file</Button>
    </div>
  </form>
</Modal>

<style>
  .dl { display: flex; flex-direction: column; gap: var(--space-3); max-width: 980px; }
  header { display: flex; align-items: center; justify-content: space-between; }
  h1 { font-size: calc(var(--font-size-base) * 28 / 14); }
  h2 { font-size: calc(var(--font-size-base) * 16 / 14); margin-top: var(--space-3); }
  .warning { display: flex; gap: var(--space-3); padding: var(--space-4); border: 1px solid var(--c-warning); border-radius: var(--radius-m); background: var(--surface-2); }
  .warning :global(svg) { color: var(--on-glass-warning); flex: none; }
  .warning p { margin: var(--space-1) 0 var(--space-3); }
  .toolbar { display: flex; align-items: center; justify-content: space-between; gap: var(--space-2); margin-top: calc(-1 * var(--space-2)); }
  .search { display: flex; gap: var(--space-2); }
  .q { flex: 1; display: flex; align-items: center; gap: var(--space-2); color: var(--c-text-dim); }
  .q input { flex: 1; }
  .help { margin: 0; font-size: calc(var(--font-size-base) * 12 / 14); }
  .check { display: flex; align-items: center; gap: var(--space-2); font-size: calc(var(--font-size-base) * 13 / 14); }
  .err { color: var(--on-glass-danger); }
  .small { font-size: calc(var(--font-size-base) * 12 / 14); }
  .analysis { display: flex; flex-direction: column; gap: var(--space-2); }
  .reason { margin: 0; padding: var(--space-3); background: var(--surface-2); border-radius: var(--radius-m); }
  .versions, .jobs { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-1); }
  .versions li, .jobs li { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-3); border-radius: var(--radius-m); background: var(--surface-2); }
  .versions li.best { outline: 1px solid var(--c-accent); }
  .versions li.off { opacity: 0.6; }
  .vmeta, .jmeta { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .vt { font-weight: 600; }
  .fmt { font-size: calc(var(--font-size-base) * 12 / 14); color: var(--on-glass-accent); }
  .excl { color: var(--on-glass-warning); }
  .why summary { cursor: pointer; color: var(--on-glass-accent); width: fit-content; }
  .why dl { display: grid; grid-template-columns: max-content 1fr; gap: 2px var(--space-3); margin: var(--space-2) 0; }
  .why dt { color: var(--c-text-dim); }
  .why dd { margin: 0; }
  .why p { margin: 0; }
  .acts { display: flex; gap: 2px; }
  .bar { height: 4px; border-radius: 4px; background: var(--c-border); overflow: hidden; margin-top: var(--space-1); }
  .bar span { display: block; height: 100%; background: var(--c-accent); transition: width var(--dur-med) linear; }
  .jobs li.failed b { color: var(--on-glass-danger); }
  .jobs li.done b { color: var(--on-glass-success); }
  .jobs li.skipped b { color: var(--on-glass-warning); }
  .histhead { display: flex; align-items: center; justify-content: space-between; }
  .batch { display: flex; flex-direction: column; gap: var(--space-3); }
  .batch textarea { resize: vertical; font-family: inherit; }
  .row { display: flex; justify-content: flex-end; gap: var(--space-2); }
</style>
