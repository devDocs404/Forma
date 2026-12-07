<script lang="ts">
  import { api, type Project } from "../lib/api";
  import { date } from "../lib/format";

  let { openProject }: { openProject: (id: number) => void } = $props();

  let projects = $state<Project[]>([]);
  let showArchived = $state(false);
  let query = $state("");

  const load = async () => (projects = await api.listProjects(showArchived));
  $effect(() => {
    showArchived;
    load();
  });

  const filtered = $derived(
    projects.filter((p) =>
      `${p.name} ${p.description}`.toLowerCase().includes(query.trim().toLowerCase()),
    ),
  );

  async function create() {
    const name = prompt("Project name");
    if (!name?.trim()) return;
    const p = await api.createProject(name);
    openProject(p.id);
  }

  async function rename(p: Project) {
    const name = prompt("Rename project", p.name);
    if (!name?.trim()) return;
    await api.updateProject({ ...p, name });
    load();
  }

  async function toggleArchive(p: Project) {
    await api.updateProject({ ...p, archived: !p.archived });
    load();
  }

  async function remove(p: Project) {
    if (!confirm(`Delete project "${p.name}"?\n\nOnly the project and its file list are removed. Your model files on disk are not touched.`)) return;
    await api.deleteProject(p.id);
    load();
  }

  function onKey(e: KeyboardEvent) {
    if (e.ctrlKey && e.key.toLowerCase() === "n") {
      e.preventDefault();
      create();
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="page">
  <header>
    <h1>Projects</h1>
    <input placeholder="Search projects…" bind:value={query} />
    <label class="muted"><input type="checkbox" bind:checked={showArchived} /> show archived</label>
    <div class="grow"></div>
    <button class="primary" onclick={create} title="Ctrl+N">New project</button>
  </header>

  <div class="card list">
    <table>
      <thead>
        <tr><th>Name</th><th class="num">Files</th><th>Modified</th><th>Created</th><th></th></tr>
      </thead>
      <tbody>
        {#each filtered as p (p.id)}
          <tr ondblclick={() => openProject(p.id)}>
            <td>
              <button class="link" onclick={() => openProject(p.id)}>{p.name}</button>
              {#if p.archived}<span class="badge">archived</span>{/if}
            </td>
            <td class="num">{p.fileCount}</td>
            <td>{date(p.updatedAt)}</td>
            <td>{date(p.createdAt)}</td>
            <td class="actions">
              <button onclick={() => rename(p)}>Rename</button>
              <button onclick={() => toggleArchive(p)}>{p.archived ? "Unarchive" : "Archive"}</button>
              <button class="danger" onclick={() => remove(p)}>Delete</button>
            </td>
          </tr>
        {:else}
          <tr><td colspan="5" class="muted">No projects.</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
</div>

<style>
  .page {
    padding: 20px 24px;
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  header {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  .grow {
    flex: 1;
  }
  .list {
    padding: 0;
    overflow: auto;
    flex: 1;
  }
  .link {
    background: none;
    border: none;
    padding: 0;
    color: var(--text);
    font-weight: 600;
  }
  .link:hover {
    color: var(--accent);
  }
  .actions {
    text-align: right;
  }
  .actions button {
    padding: 2px 8px;
    font-size: 12px;
  }
</style>
