<script lang="ts">
  import { api, type Project } from "../../lib/api";
  import { computeBom } from "../../lib/bom";
  import BomEditor from "../../lib/BomEditor.svelte";
  import BomImport from "../../lib/BomImport.svelte";
  import { ago, matches, money } from "../../lib/format";
  import { editBom, go, isPandoraConnected, pandora, syncPandora, toast } from "../../lib/stores.svelte";
  import Icon from "../../lib/ui/Icon.svelte";

  let { project, refresh }: { project: Project; refresh: () => Promise<void> } = $props();

  let query = $state("");
  let importing = $state(false);
  const linked = $derived(pandora.snapshot?.projects.find((p) => p.id === project.pandoraProjectId) ?? null);

  const candidates = $derived(
    (pandora.snapshot?.projects ?? []).filter((p) => matches(p.name, query)).map((p) => ({
      p,
      bom: computeBom(p, pandora.snapshot!),
    })),
  );

  async function link(id: number | null, quiet = false) {
    await api.linkPandoraProject(project.id, id);
    if (!quiet) toast(id == null ? "BOM unlinked" : "BOM linked", "ok");
    refresh();
  }

  async function createBlank() {
    const id = await editBom({ op: "createProject", name: project.name, notes: null }, `Created BOM “${project.name}” in Pandora`);
    if (id != null) await link(id, true);
  }
</script>

<div class="page">
  {#if !isPandoraConnected() && !pandora.snapshot}
    <div class="empty fade-in">
      <div class="icon-wrap"><Icon name="cpu" size={20} /></div>
      <h2>Connect your Pandora inventory</h2>
      <p>Link this print project to a Pandora project to see its electronics BOM: stock checks, shortages and ₹ cost next to the printed parts.</p>
      <button class="primary" onclick={() => go({ view: "settings" })}><Icon name="link" size={14} /> Connect Pandora</button>
    </div>
  {:else if linked}
    <div class="fill fade-in">
      <BomEditor bom={linked} ondeleted={() => link(null, true)}>
        {#snippet actions()}
          <button class="sm ghost" onclick={() => syncPandora()} disabled={pandora.syncing} title="Re-read Pandora"><Icon name="refresh" size={13} /></button>
          <button class="sm" onclick={() => link(null)}>Unlink</button>
        {/snippet}
      </BomEditor>
    </div>
  {:else}
    <div class="picker fade-in">
      <div>
        <h2>Electronics BOM</h2>
        <p class="muted">Give this build a BOM in Pandora. Its stock check and ₹ cost sit next to the printed parts and add to the quote.</p>
      </div>
      {#if project.pandoraProjectId && !linked}
        <p class="warn-note"><Icon name="alert" size={13} /> The linked Pandora project no longer exists. Pick another.</p>
      {/if}
      <div class="new">
        <button class="new-opt" onclick={createBlank} disabled={pandora.saving}>
          <span class="new-icon"><Icon name="plus" size={16} /></span>
          <span class="left grow"><span class="opt-name">New empty BOM</span><span class="faint">Named “{project.name}”, add parts from inventory</span></span>
        </button>
        <button class="new-opt" onclick={() => (importing = true)} disabled={pandora.saving}>
          <span class="new-icon"><Icon name="upload" size={16} /></span>
          <span class="left grow"><span class="opt-name">Import a BOM file</span><span class="faint">KiCad / EasyEDA CSV, matched to your stock</span></span>
        </button>
      </div>
      {#if candidates.length}
        <div class="divider faint">or link an existing Pandora BOM</div>
        <div class="search">
          <Icon name="search" size={14} />
          <input bind:value={query} placeholder="Filter Pandora projects" />
        </div>
      {/if}
      <div class="options">
        {#each candidates as c (c.p.id)}
          <button class="option" onclick={() => link(c.p.id)}>
            <Icon name="file" size={16} />
            <span class="grow left">
              <span class="opt-name">{c.p.name}</span>
              <span class="faint">{c.p.lines.length} lines · {c.p.status} · {ago(c.p.updatedAt)}</span>
            </span>
            {#if c.bom.shortLines}<span class="badge warn">{c.bom.shortLines} short</span>{/if}
            <span class="mono">{money(c.bom.cost)}</span>
            <Icon name="chevronRight" size={14} />
          </button>
        {:else}
          {#if query}<p class="faint pad">No Pandora BOMs match.</p>{/if}
        {/each}
      </div>
    </div>
  {/if}
</div>

{#if importing}
  <BomImport
    onclose={() => (importing = false)}
    ondone={(id) => link(id, true)}
  />
{/if}

<style>
  .page {
    height: 100%;
    display: grid;
    grid-template-rows: auto 1fr;
    gap: 14px;
    padding: 16px 20px;
    min-height: 0;
  }
  .warn {
    color: var(--warn);
  }
  .picker {
    grid-row: 1 / -1;
    max-width: 680px;
    width: 100%;
    margin: 12px auto;
    display: grid;
    gap: 14px;
    align-content: start;
  }
  .picker p {
    margin: 4px 0 0;
  }
  .fill {
    grid-row: 1 / -1;
    min-height: 0;
    height: 100%;
  }
  .new {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .new-opt {
    height: auto;
    padding: 14px;
    gap: 12px;
    justify-content: flex-start;
    font-weight: 400;
    border-radius: var(--radius-lg);
  }
  .new-opt:hover:not(:disabled) {
    border-color: var(--link);
  }
  .new-icon {
    width: 34px;
    height: 34px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 8px;
    background: var(--surface-2);
    color: var(--ink);
  }
  .divider {
    font-size: 12px;
    text-align: center;
    margin-top: 6px;
  }
  .pad {
    padding: 14px;
    margin: 0;
  }
  .options:empty {
    display: none;
  }
  .options {
    display: grid;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    overflow: hidden;
  }
  .option {
    height: 56px;
    border: none;
    border-bottom: 1px solid var(--border);
    border-radius: 0;
    justify-content: flex-start;
    gap: 12px;
    padding: 0 14px;
    font-weight: 400;
  }
  .option:last-child {
    border-bottom: none;
  }
  .left {
    display: grid;
    text-align: left;
    line-height: 18px;
  }
  .opt-name {
    font-weight: 500;
  }
  .left .faint {
    font-size: 12px;
  }
  .warn-note {
    display: flex;
    gap: 6px;
    align-items: center;
    color: var(--warn);
  }
</style>
