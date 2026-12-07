<script lang="ts">
  import { api, type ProjectOverview } from "../../lib/api";
  import { computeBom } from "../../lib/bom";
  import BomTable from "../../lib/BomTable.svelte";
  import { ago, matches, money } from "../../lib/format";
  import { go, pandora } from "../../lib/stores.svelte";
  import Icon from "../../lib/ui/Icon.svelte";
  import Connect from "./Connect.svelte";

  let { id }: { id?: number } = $props();

  let query = $state("");
  let status = $state<"all" | "planned" | "built">("all");
  let units = $state(1);
  let printProjects = $state<ProjectOverview[]>([]);
  api.projectOverviews(true).then((p) => (printProjects = p));

  const list = $derived(
    (pandora.snapshot?.projects ?? [])
      .filter((p) => (status === "all" || p.status === status) && matches(p.name, query))
      .map((p) => ({ p, bom: computeBom(p, pandora.snapshot!) })),
  );
  const current = $derived(pandora.snapshot?.projects.find((p) => p.id === id) ?? list[0]?.p ?? null);
  const bom = $derived(current && pandora.snapshot ? computeBom(current, pandora.snapshot, units) : null);
  const linkedPrints = $derived(printProjects.filter((o) => o.project.pandoraProjectId === current?.id));

  $effect(() => {
    id;
    units = 1;
  });
</script>

{#if !pandora.snapshot}
  <Connect />
{:else}
  <div class="layout">
    <aside class="side">
      <div class="side-tools">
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
      {#if current && bom}
        <div class="head fade-in">
          <div class="grow">
            <div class="row">
              <h1>{current.name}</h1>
              <span class="badge" class:link={current.status === "planned"} class:ok={current.status === "built"}>{current.status}</span>
            </div>
            <div class="row sub">
              <span class="faint">Updated {ago(current.updatedAt)}</span>
              {#each linkedPrints as o}
                <button class="sm ghost" onclick={() => go({ view: "project", id: o.project.id, tab: "cost" })}>
                  <Icon name="box" size={13} /> {o.project.name} · prints {money(o.totals.supplierCost)}
                </button>
              {/each}
            </div>
          </div>
          <div class="units">
            <span class="faint small">Build</span>
            <div class="stepper">
              <button class="icon sm" onclick={() => (units = Math.max(1, units - 1))} aria-label="Fewer">−</button>
              <input type="number" min="1" bind:value={units} aria-label="Units" />
              <button class="icon sm" onclick={() => units++} aria-label="More">+</button>
            </div>
          </div>
          <div class="stat right"><span class="label">BOM cost</span><span class="value">{money(bom.cost)}</span></div>
        </div>
        {#if current.notes}<p class="notes muted">{current.notes}</p>{/if}
        <div class="panel table-panel"><BomTable {bom} {units} /></div>
      {:else}
        <div class="empty"><div class="icon-wrap"><Icon name="file" size={20} /></div><h2>No BOMs in Pandora yet</h2><p>Create a project with a BOM in Pandora, then sync. It shows up here with stock checks and ₹ cost, and you can link it to a print project.</p></div>
      {/if}
    </section>
  </div>
{/if}

<style>
  .layout {
    height: 100%;
    display: grid;
    grid-template-columns: 300px 1fr;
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
    grid-template-rows: auto auto 1fr;
    gap: 12px;
  }
  .head {
    display: flex;
    align-items: flex-end;
    gap: 24px;
  }
  .sub {
    margin-top: 4px;
    flex-wrap: wrap;
  }
  .units {
    display: grid;
    gap: 4px;
    justify-items: end;
  }
  .small {
    font-size: 12px;
  }
  .stepper {
    display: flex;
    gap: 4px;
  }
  .stepper input {
    width: 56px;
    height: 26px;
    text-align: center;
  }
  .right {
    text-align: right;
  }
  .notes {
    margin: 0;
    white-space: pre-wrap;
  }
  .table-panel {
    min-height: 0;
    overflow: hidden;
  }
</style>
