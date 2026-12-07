<!-- Ctrl+K: jump to any print project, part, BOM or action. -->
<script lang="ts">
  import { api, type ProjectOverview } from "../api";
  import { matches, money } from "../format";
  import { go, palette, pandora, promptDialog, syncPandora, toast } from "../stores.svelte";
  import Icon, { type IconName } from "./Icon.svelte";

  type Item = { id: string; group: string; icon: IconName; label: string; hint?: string; run: () => void };

  let query = $state("");
  let active = $state(0);
  let projects = $state<ProjectOverview[]>([]);
  let input = $state<HTMLInputElement>();
  let list = $state<HTMLDivElement>();

  $effect(() => {
    if (!palette.open) return;
    query = "";
    active = 0;
    api.projectOverviews(true).then((p) => (projects = p));
    queueMicrotask(() => input?.focus());
  });

  async function newProject() {
    const name = await promptDialog({ title: "New print project", placeholder: "e.g. Sensor hub enclosure", confirmLabel: "Create" });
    if (!name) return;
    const p = await api.createProject(name);
    toast(`Created “${p.name}”`, "ok");
    go({ view: "project", id: p.id, tab: "models" });
  }

  const actions: Item[] = [
    { id: "a-new", group: "Actions", icon: "plus", label: "New print project", run: newProject },
    { id: "a-sync", group: "Actions", icon: "refresh", label: "Sync Pandora inventory", run: () => syncPandora() },
    { id: "a-low", group: "Actions", icon: "alert", label: "Show low-stock parts", run: () => go({ view: "parts", filter: "low" }) },
    { id: "n-projects", group: "Go to", icon: "box", label: "Print projects", run: () => go({ view: "projects" }) },
    { id: "n-materials", group: "Go to", icon: "layers", label: "Materials & supplier rates", run: () => go({ view: "materials" }) },
    { id: "n-parts", group: "Go to", icon: "cpu", label: "Inventory parts", run: () => go({ view: "parts" }) },
    { id: "n-boms", group: "Go to", icon: "file", label: "Inventory BOMs", run: () => go({ view: "boms" }) },
    { id: "n-settings", group: "Go to", icon: "settings", label: "Settings", run: () => go({ view: "settings" }) },
  ];

  const items = $derived.by(() => {
    const q = query.trim();
    const out: Item[] = actions.filter((a) => !q || matches(a.label, q));
    const limit = q ? 8 : 5;
    out.push(
      ...projects
        .filter((p) => !q || matches(p.project.name, q))
        .slice(0, limit)
        .map<Item>((p) => ({
          id: `p-${p.project.id}`,
          group: "Print projects",
          icon: "box",
          label: p.project.name,
          hint: `${p.totals.files} files · ${money(p.totals.supplierCost)}`,
          run: () => go({ view: "project", id: p.project.id, tab: "models" }),
        })),
    );
    if (q && pandora.snapshot) {
      out.push(
        ...pandora.snapshot.parts
          .filter((p) => matches(`${p.name} ${p.value ?? ""} ${p.package ?? ""} ${p.category} ${p.location ?? ""}`, q))
          .slice(0, 8)
          .map<Item>((p) => ({
            id: `part-${p.id}`,
            group: "Parts",
            icon: "cpu",
            label: p.name,
            hint: `${[p.value, p.package].filter(Boolean).join(" · ")}  ·  ${p.available} avail`,
            run: () => go({ view: "parts", partId: p.id }),
          })),
        ...pandora.snapshot.projects
          .filter((p) => matches(p.name, q))
          .slice(0, 5)
          .map<Item>((p) => ({
            id: `bom-${p.id}`,
            group: "BOMs",
            icon: "file",
            label: p.name,
            hint: `${p.lines.length} lines · ${p.status}`,
            run: () => go({ view: "boms", id: p.id }),
          })),
      );
    }
    return out;
  });

  $effect(() => {
    query;
    active = 0;
  });

  function run(item: Item | undefined) {
    if (!item) return;
    palette.open = false;
    item.run();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      active = Math.min(items.length - 1, active + 1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      active = Math.max(0, active - 1);
    } else if (e.key === "Enter") {
      e.preventDefault();
      run(items[active]);
    } else if (e.key === "Escape") {
      e.preventDefault();
      palette.open = false;
    } else return;
    queueMicrotask(() => list?.querySelector(".on")?.scrollIntoView({ block: "nearest" }));
  }
</script>

{#if palette.open}
  <div class="backdrop" role="presentation" onmousedown={(e) => e.target === e.currentTarget && (palette.open = false)}>
    <div class="palette" role="dialog" aria-label="Command palette">
      <div class="field">
        <Icon name="search" />
        <input bind:this={input} bind:value={query} onkeydown={onKey} placeholder="Search projects, parts, BOMs, actions…" />
        <kbd>Esc</kbd>
      </div>
      <div class="list" bind:this={list}>
        {#each items as item, i (item.id)}
          {#if i === 0 || items[i - 1].group !== item.group}
            <div class="group">{item.group}</div>
          {/if}
          <button class="item" class:on={i === active} onmousemove={() => (active = i)} onclick={() => run(item)}>
            <Icon name={item.icon} size={15} />
            <span class="label truncate">{item.label}</span>
            {#if item.hint}<span class="hint mono truncate">{item.hint}</span>{/if}
            {#if i === active}<Icon name="cornerDownLeft" size={13} />{/if}
          </button>
        {:else}
          <div class="none">No matches for “{query}”</div>
        {/each}
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 90;
    background: rgb(0 0 0 / 0.55);
    display: grid;
    place-items: start center;
    padding-top: 12vh;
    animation: fade 0.1s ease-out;
  }
  .palette {
    width: min(620px, 92vw);
    background: var(--surface);
    border: 1px solid var(--border-strong);
    border-radius: 12px;
    overflow: hidden;
    box-shadow: 0 24px 64px rgb(0 0 0 / 0.6);
    animation: pop 0.14s ease-out;
  }
  .field {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 14px;
    border-bottom: 1px solid var(--border);
    color: var(--faint);
  }
  .field input {
    flex: 1;
    height: 50px;
    border: none;
    background: transparent;
    font-size: 15px;
    padding: 0;
    box-shadow: none;
  }
  .list {
    max-height: 420px;
    overflow: auto;
    padding: 6px;
  }
  .group {
    font-size: 11px;
    color: var(--faint);
    padding: 10px 10px 4px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  .item {
    width: 100%;
    justify-content: flex-start;
    gap: 10px;
    height: 38px;
    border: none;
    background: transparent;
    color: var(--body);
    font-weight: 400;
  }
  .item.on {
    background: var(--surface-3);
    color: var(--ink);
  }
  .label {
    color: var(--ink);
  }
  .hint {
    margin-left: auto;
    font-size: 11.5px;
    color: var(--faint);
    max-width: 50%;
  }
  .none {
    padding: 28px;
    text-align: center;
    color: var(--faint);
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  @keyframes pop {
    from {
      opacity: 0;
      transform: translateY(-8px) scale(0.985);
    }
  }
</style>
