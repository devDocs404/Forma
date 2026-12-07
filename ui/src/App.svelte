<script lang="ts">
  import Dashboard from "./views/Dashboard.svelte";
  import Projects from "./views/Projects.svelte";
  import ProjectWorkspace from "./views/ProjectWorkspace.svelte";
  import Materials from "./views/Materials.svelte";
  import Settings from "./views/Settings.svelte";

  type Route = { name: "dashboard" | "projects" | "materials" | "settings" } | { name: "project"; id: number };

  let route = $state<Route>({ name: "dashboard" });
  const go = (r: Route) => (route = r);
  const openProject = (id: number) => go({ name: "project", id });

  const nav = [
    { name: "dashboard", label: "Dashboard" },
    { name: "projects", label: "All Projects" },
    { name: "materials", label: "Materials" },
    { name: "settings", label: "Settings" },
  ] as const;
</script>

<div class="shell">
  <aside>
    <div class="brand">Forma</div>
    {#each nav as n}
      <button
        class="nav"
        class:active={route.name === n.name || (n.name === "projects" && route.name === "project")}
        onclick={() => go({ name: n.name })}>{n.label}</button
      >
    {/each}
    <div class="grow"></div>
    <div class="note">v0.1 · offline</div>
  </aside>
  <main>
    {#if route.name === "dashboard"}
      <Dashboard {openProject} />
    {:else if route.name === "projects"}
      <Projects {openProject} />
    {:else if route.name === "project"}
      {#key route.id}
        <ProjectWorkspace id={route.id} onClose={() => go({ name: "projects" })} />
      {/key}
    {:else if route.name === "materials"}
      <Materials />
    {:else}
      <Settings />
    {/if}
  </main>
</div>

<style>
  .shell {
    display: grid;
    grid-template-columns: 190px 1fr;
    height: 100%;
  }
  aside {
    background: var(--panel);
    border-right: 1px solid var(--border);
    padding: 14px 10px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .brand {
    font-size: 20px;
    font-weight: 700;
    letter-spacing: 0.04em;
    padding: 4px 10px 16px;
    color: var(--accent);
  }
  .nav {
    text-align: left;
    background: transparent;
    border-color: transparent;
  }
  .nav.active {
    background: var(--panel-2);
    border-color: var(--border);
  }
  .grow {
    flex: 1;
  }
  .note {
    padding: 0 10px;
  }
  main {
    overflow: hidden;
    min-width: 0;
  }
</style>
