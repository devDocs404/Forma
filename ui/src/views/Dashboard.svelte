<script lang="ts">
  import { api, type Dashboard } from "../lib/api";
  import { date, grams, int, money } from "../lib/format";

  let { openProject }: { openProject: (id: number) => void } = $props();

  let data = $state<Dashboard | null>(null);
  let error = $state<string | null>(null);

  api.dashboard().then((d) => (data = d)).catch((e) => (error = String(e)));

  async function newProject() {
    const name = prompt("Project name");
    if (!name?.trim()) return;
    const p = await api.createProject(name);
    openProject(p.id);
  }
</script>

<div class="page">
  <header>
    <h1>Dashboard</h1>
    <button class="primary" onclick={newProject}>New project</button>
  </header>

  {#if error}<p class="muted">{error}</p>{/if}
  {#if data}
    <div class="stats">
      <div class="card"><h3>Projects</h3><div class="big">{int(data.projectCount)}</div></div>
      <div class="card"><h3>Models</h3><div class="big">{int(data.fileCount)}</div></div>
      <div class="card"><h3>Est. filament</h3><div class="big">{grams(data.totalWeightG)}</div></div>
      <div class="card"><h3>Est. material cost</h3><div class="big">{money(data.totalCost)}</div></div>
    </div>
    <p class="note">Filament and cost are estimates from mesh geometry and print settings, not slicer output.</p>

    <h2>Recently modified projects</h2>
    {#if data.recentProjects.length === 0}
      <p class="muted">No projects yet. Create one to start importing STL files.</p>
    {:else}
      <div class="recent">
        {#each data.recentProjects as p}
          <button class="card proj" onclick={() => openProject(p.id)}>
            <strong>{p.name}</strong>
            <span class="muted">{p.fileCount} files · {date(p.updatedAt)}</span>
          </button>
        {/each}
      </div>
    {/if}
  {/if}
</div>

<style>
  .page {
    padding: 20px 24px;
    overflow: auto;
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .stats {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 12px;
  }
  .big {
    font-size: 26px;
    font-weight: 600;
    margin-top: 6px;
  }
  .recent {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 10px;
  }
  .proj {
    display: flex;
    flex-direction: column;
    gap: 4px;
    text-align: left;
  }
</style>
