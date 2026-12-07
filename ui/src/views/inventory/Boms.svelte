<script lang="ts">
  import { api, type ProjectOverview } from "../../lib/api";
  import { computeBom } from "../../lib/bom";
  import BomEditor from "../../lib/BomEditor.svelte";
  import BomImport from "../../lib/BomImport.svelte";
  import { matches, money } from "../../lib/format";
  import { editBom, go, pandora, promptDialog } from "../../lib/stores.svelte";
  import Icon from "../../lib/ui/Icon.svelte";
  import Connect from "./Connect.svelte";

  let { id }: { id?: number } = $props();

  let query = $state("");
  let status = $state<"all" | "planned" | "built">("all");
  let importing = $state(false);
  let printProjects = $state<ProjectOverview[]>([]);
  api.projectOverviews(true).then((p) => (printProjects = p));

  const list = $derived(
    (pandora.snapshot?.projects ?? [])
      .filter((p) => (status === "all" || p.status === status) && matches(p.name, query))
      .map((p) => ({ p, bom: computeBom(p, pandora.snapshot!) })),
  );
  const current = $derived(pandora.snapshot?.projects.find((p) => p.id === id) ?? list[0]?.p ?? null);
  const linkedPrints = $derived(printProjects.filter((o) => o.project.pandoraProjectId === current?.id));

  async function create() {
    const name = await promptDialog({ title: "New BOM", message: "Saved to Pandora as a planned project.", placeholder: "e.g. Sensor hub v0.2", confirmLabel: "Create" });
    if (!name?.trim()) return;
    const newId = await editBom({ op: "createProject", name: name.trim(), notes: null }, `Created ${name.trim()}`);
    if (newId != null) go({ view: "boms", id: newId });
  }
</script>

{#if !pandora.snapshot}
  <Connect />
{:else}
  <div class="layout">
    <aside class="side">
      <div class="side-tools">
        <div class="row create">
          <button class="primary sm grow" onclick={create}><Icon name="plus" size={13} /> New BOM</button>
          <button class="sm" onclick={() => (importing = true)} title="Create a BOM from a KiCad / CSV file"><Icon name="upload" size={13} /> Import</button>
        </div>
        <div class="search">
          <Icon name="search" size={14} />
          <input bind:value={query} placeholder="Filter BOMs" />
        </div>
        <div class="seg">
          {#each ["all", "planned", "built"] as const as s}
            <button class:on={status === s} onclick={() => (status = s)}>{s[0].toUpperCase() + s.slice(1)}</button>
          {/each}
        </div>
      </div>
      <div class="items">
        {#each list as { p, bom: b } (p.id)}
          <button class="item" class:on={current?.id === p.id} onclick={() => go({ view: "boms", id: p.id })}>
            <span class="row top">
              <span class="truncate name">{p.name}</span>
              <span class="mono cost">{money(b.cost)}</span>
            </span>
            <span class="row meta">
              <span class="badge" class:link={p.status === "planned"} class:ok={p.status === "built"}>{p.status}</span>
              <span class="faint">{p.lines.length} lines</span>
              {#if b.shortLines && p.status === "planned"}<span class="badge warn">{b.shortLines} short</span>{/if}
            </span>
          </button>
        {:else}
          <p class="faint pad">{pandora.snapshot?.projects.length ? "No BOMs match." : "No projects in Pandora yet."}</p>
        {/each}
      </div>
    </aside>

    <section class="main">
      {#if current}
        {#key current.id}
          <div class="fade-in fill">
            <BomEditor bom={current} ondeleted={() => go({ view: "boms" })}>
              {#snippet actions()}
                {#each linkedPrints as o}
                  <button class="sm ghost" onclick={() => go({ view: "project", id: o.project.id, tab: "cost" })} title="Linked print project">
                    <Icon name="box" size={13} /> {o.project.name} · {money(o.totals.supplierCost)}
                  </button>
                {/each}
              {/snippet}
            </BomEditor>
          </div>
        {/key}
        {#if current.notes}<p class="notes muted">{current.notes}</p>{/if}
      {:else}
        <div class="empty">
          <div class="icon-wrap"><Icon name="file" size={20} /></div>
          <h2>No BOMs yet</h2>
          <p>Create one here and add parts from your inventory, or import a KiCad / EasyEDA BOM. It is saved straight to Pandora, with stock checks and ₹ cost.</p>
          <div class="row">
            <button class="primary" onclick={create}><Icon name="plus" size={14} /> New BOM</button>
            <button onclick={() => (importing = true)}><Icon name="upload" size={14} /> Import a BOM file</button>
          </div>
        </div>
      {/if}
    </section>
  </div>
{/if}

{#if importing}
  <BomImport onclose={() => (importing = false)} ondone={(newId) => go({ view: "boms", id: newId })} />
{/if}

<style>
  .layout {
    height: 100%;
    display: grid;
    grid-template-columns: 300px minmax(0, 1fr);
    min-height: 0;
  }
  .side {
    border-right: 1px solid var(--border);
    display: grid;
    grid-template-rows: auto 1fr;
    min-height: 0;
  }
  .side-tools {
    display: grid;
    gap: 8px;
    padding: 12px;
    border-bottom: 1px solid var(--border);
  }
  .seg button {
    flex: 1;
  }
  .items {
    overflow: auto;
    padding: 6px;
  }
  .item {
    width: 100%;
    height: auto;
    display: grid;
    gap: 4px;
    padding: 10px;
    border: none;
    background: transparent;
    text-align: left;
    font-weight: 400;
  }
  .item:hover {
    background: var(--surface);
  }
  .item.on {
    background: var(--surface-2);
  }
  .top {
    justify-content: space-between;
  }
  .name {
    font-weight: 500;
  }
  .cost {
    font-size: 12px;
    color: var(--body);
  }
  .meta {
    gap: 6px;
    font-size: 12px;
  }
  .pad {
    padding: 12px;
  }
  .main {
    min-width: 0;
    min-height: 0;
    padding: 16px 20px;
    display: grid;
    grid-template-rows: 1fr auto;
    gap: 12px;
  }
  .fill {
    min-height: 0;
    height: 100%;
  }
  .create {
    gap: 6px;
  }
  .notes {
    margin: 0;
    white-space: pre-wrap;
  }
</style>
