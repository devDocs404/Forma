<script lang="ts">
  import { api, type Project } from "../../lib/api";
  import { computeBom } from "../../lib/bom";
  import BomTable from "../../lib/BomTable.svelte";
  import { ago, matches, money } from "../../lib/format";
  import { go, isPandoraConnected, pandora, syncPandora, toast } from "../../lib/stores.svelte";
  import Icon from "../../lib/ui/Icon.svelte";

  let { project, refresh }: { project: Project; refresh: () => Promise<void> } = $props();

  let query = $state("");
  const linked = $derived(pandora.snapshot?.projects.find((p) => p.id === project.pandoraProjectId) ?? null);
  const bom = $derived(linked && pandora.snapshot ? computeBom(linked, pandora.snapshot) : null);

  const candidates = $derived(
    (pandora.snapshot?.projects ?? []).filter((p) => matches(p.name, query)).map((p) => ({
      p,
      bom: computeBom(p, pandora.snapshot!),
    })),
  );

  async function link(id: number | null) {
    await api.linkPandoraProject(project.id, id);
    toast(id == null ? "BOM unlinked" : "BOM linked", "ok");
    refresh();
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
  {:else if linked && bom}
    <div class="head">
      <div>
        <div class="row">
          <h2>{linked.name}</h2>
          <span class="badge" class:ok={linked.status === "built"} class:link={linked.status === "planned"}>{linked.status}</span>
        </div>
        <p class="muted small">
          Electronics BOM from Pandora · synced {pandora.snapshot ? ago(pandora.snapshot.syncedAt) : "never"}
        </p>
      </div>
      <div class="grow"></div>
      <div class="chips">
        <div class="stat"><span class="label">Lines</span><span class="value sm">{bom.rows.length}</span></div>
        <div class="stat"><span class="label">Short</span><span class="value sm" class:warn={bom.shortLines}>{bom.shortLines}</span></div>
        <div class="stat"><span class="label">BOM cost</span><span class="value sm">{money(bom.cost)}</span></div>
      </div>
      <button class="sm ghost" onclick={() => syncPandora()} disabled={pandora.syncing}><Icon name="refresh" size={13} /> Sync</button>
      <button class="sm" onclick={() => link(null)}>Unlink</button>
    </div>
    <div class="panel table-panel"><BomTable {bom} /></div>
  {:else}
    <div class="picker fade-in">
      <div>
        <h2>Link an electronics BOM</h2>
        <p class="muted">Pick the Pandora project that holds this build's components. Its cost is added to the print quote.</p>
      </div>
      {#if project.pandoraProjectId && !linked}
        <p class="warn-note"><Icon name="alert" size={13} /> The linked Pandora project no longer exists. Pick another.</p>
      {/if}
      <div class="search">
        <Icon name="search" size={14} />
        <input bind:value={query} placeholder="Filter Pandora projects" />
      </div>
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
          <p class="faint">{pandora.snapshot ? "No Pandora projects match." : "Sync Pandora to load its projects."}</p>
        {/each}
      </div>
    </div>
  {/if}
</div>

<style>
  .page {
    height: 100%;
    display: grid;
    grid-template-rows: auto 1fr;
    gap: 14px;
    padding: 16px 20px;
    min-height: 0;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .small {
    margin: 2px 0 0;
    font-size: 12.5px;
  }
  .chips {
    display: flex;
    gap: 24px;
    margin-right: 8px;
  }
  .value.sm {
    font-size: 16px;
    line-height: 22px;
  }
  .warn {
    color: var(--warn);
  }
  .table-panel {
    min-height: 0;
    overflow: hidden;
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
