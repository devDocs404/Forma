<script lang="ts">
  import { CAD_EXTENSIONS, isCad } from "../../lib/cad";
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { api, onFileUpdated, type FileSummary, type ProjectSummary, type SlicerImport } from "../../lib/api";
  import SlicerAssign from "../../lib/SlicerAssign.svelte";
  import { computeQuote, quoteFor } from "../../lib/quote.svelte";
  import { isSlicerFile, loadSlicerFiles, SLICER_EXTENSIONS } from "../../lib/slicer";
  import { computeBom } from "../../lib/bom";
  import { money } from "../../lib/format";
  import { go, pandora, promptDialog, toast, type ProjectTab } from "../../lib/stores.svelte";
  import Icon from "../../lib/ui/Icon.svelte";
  import Models from "./Models.svelte";
  import Bom from "./Bom.svelte";
  import Cost from "./Cost.svelte";
  import PrintSettingsPanel from "./PrintSettingsPanel.svelte";

  let { id, tab }: { id: number; tab: ProjectTab } = $props();

  let summary = $state<ProjectSummary | null>(null);
  let missing = $state(false);
  let dragging = $state(false);
  let showSettings = $state(false);
  let unmatched = $state<SlicerImport[]>([]);

  async function refresh() {
    try {
      summary = await api.projectSummary(id);
    } catch {
      missing = true;
    }
  }

  let timer: ReturnType<typeof setTimeout> | undefined;
  const scheduleRefresh = () => {
    clearTimeout(timer);
    timer = setTimeout(refresh, 100);
  };

  onMount(() => {
    refresh();
    const unlisten = [
      onFileUpdated((f) => f.projectId === id && scheduleRefresh()),
      getCurrentWebview().onDragDropEvent((e) => {
        const p = e.payload;
        if (p.type === "enter" || p.type === "over") dragging = true;
        else if (p.type === "leave") dragging = false;
        else if (p.type === "drop") {
          dragging = false;
          importPaths(p.paths);
        }
      }),
    ];
    return () => {
      clearTimeout(timer);
      unlisten.forEach((u) => u.then((f) => f()));
    };
  });

  const setTab = (t: ProjectTab) => go({ view: "project", id, tab: t });

  /** Reads slicer files; with `target`, all of them go to that model. */
  async function loadSlicer(paths: string[], target?: FileSummary) {
    if (!summary || !paths.length) return;
    unmatched = await loadSlicerFiles(id, paths, summary.files.filter((f) => !isCad(f)), target);
    refresh();
  }

  async function pickSlicerFiles(target?: FileSummary) {
    const r = await open({
      multiple: !target,
      title: target ? `Slicer file for ${target.name}` : "Slicer files (G-code or sliced 3MF)",
      filters: [{ name: "Sliced files", extensions: SLICER_EXTENSIONS }],
    });
    if (r) loadSlicer(Array.isArray(r) ? r : [r], target);
  }

  async function importPaths(all: string[]) {
    // BOM files are handled by the BOM import dialog.
    all = all.filter((p) => !/\.(csv|tsv|txt)$/i.test(p));
    const slicerFiles = all.filter(isSlicerFile);
    if (slicerFiles.length) loadSlicer(slicerFiles);
    const paths = all.filter((p) => !isSlicerFile(p));
    if (!paths.length) return;
    const added = await api.importPaths(id, paths);
    if (tab !== "models") setTab("models");
    toast(added.length ? `Importing ${added.length} file${added.length > 1 ? "s" : ""}…` : "Those files are already in this project", added.length ? "info" : "info");
    refresh();
  }

  async function importFiles() {
    const r = await open({
      multiple: true,
      filters: [
        { name: "Models and CAD files", extensions: ["stl", ...CAD_EXTENSIONS] },
        { name: "STL models", extensions: ["stl"] },
        { name: "CAD files (STEP, 3MF, SCAD…)", extensions: CAD_EXTENSIONS },
      ],
    });
    if (r) importPaths(Array.isArray(r) ? r : [r]);
  }

  async function importFolder() {
    const r = await open({ directory: true, multiple: false });
    if (typeof r === "string") importPaths([r]);
  }

  async function recheck() {
    const n = await api.checkFiles(id);
    toast(n ? `Re-analysing ${n} file${n > 1 ? "s" : ""}` : "All files are up to date", "ok");
    refresh();
  }

  async function rename() {
    if (!summary) return;
    const name = await promptDialog({ title: "Rename project", value: summary.project.name, confirmLabel: "Rename" });
    if (!name) return;
    await api.updateProject({ ...summary.project, name });
    refresh();
  }

  const linked = $derived(pandora.snapshot?.projects.find((p) => p.id === summary?.project.pandoraProjectId) ?? null);
  const bom = $derived(linked && pandora.snapshot ? computeBom(linked, pandora.snapshot) : null);
  // Same figure as the Cost tab's quote.
  const total = $derived.by(() => {
    if (!summary) return 0;
    const q = quoteFor(summary);
    const units = Math.max(1, Math.round(q.units) || 1);
    const b = linked && pandora.snapshot ? computeBom(linked, pandora.snapshot, units) : null;
    return computeQuote(summary, q, b).total;
  });

  function onKey(e: KeyboardEvent) {
    const inField = (e.target as HTMLElement).closest("input, textarea, select");
    const k = e.key.toLowerCase();
    if (e.ctrlKey && k === "o") {
      e.preventDefault();
      importFiles();
    } else if (e.key === "F5") {
      e.preventDefault();
      recheck();
    } else if (e.key === "Escape" && showSettings && !inField) {
      showSettings = false;
    } else if (!inField && !e.ctrlKey && !e.altKey && ["1", "2", "3"].includes(e.key)) {
      setTab((["models", "bom", "cost"] as const)[Number(e.key) - 1]);
    } else if (e.key === "Backspace" && e.altKey) {
      go({ view: "projects" });
    }
  }
</script>

<svelte:window onkeydown={onKey} />

{#if missing}
  <div class="empty">
    <h2>Project not found</h2>
    <button onclick={() => go({ view: "projects" })}><Icon name="arrowLeft" size={14} /> All projects</button>
  </div>
{:else}
  <div class="project" class:dragging>
    <header class="subbar">
      <button class="crumb ghost sm" onclick={() => go({ view: "projects" })}>Projects</button>
      <span class="faint">/</span>
      <button class="name ghost sm" ondblclick={rename} title="Double-click to rename">{summary?.project.name ?? "…"}</button>
      {#if summary?.project.isTemplate}<span class="badge link" title="Editing a template. New projects made from it copy these models and settings.">Template</span>{/if}

      <nav class="tabs" aria-label="Project views">
        <button class:on={tab === "models"} onclick={() => setTab("models")}>
          Models <span class="count">{summary?.totals.files ?? 0}</span>
        </button>
        <button class:on={tab === "bom"} onclick={() => setTab("bom")}>
          BOM
          {#if bom}<span class="count" class:warn={bom.shortLines > 0}>{bom.rows.length}</span>{/if}
        </button>
        <button class:on={tab === "cost"} onclick={() => setTab("cost")}>
          Cost <span class="count mono">{money(total)}</span>
        </button>
      </nav>

      <div class="grow"></div>

      {#if tab === "models"}
        <button class="ghost sm" onclick={recheck} title="Find missing or changed files and re-analyse (F5)"><Icon name="refresh" size={14} /> Re-check</button>
        <button class="ghost sm" onclick={importFolder}><Icon name="folder" size={14} /> Folder</button>
        <button class="ghost sm" onclick={() => pickSlicerFiles()} title="Read weight and print time from Cura, PrusaSlicer, OrcaSlicer or Bambu G-code / sliced 3MF">
          <Icon name="layers" size={14} /> Slicer files
        </button>
        <button class="sm" onclick={importFiles} title="Ctrl+O"><Icon name="upload" size={14} /> Import</button>
      {/if}
      <button class="sm" class:active={showSettings} onclick={() => (showSettings = !showSettings)}>
        <Icon name="sliders" size={14} /> Print settings
      </button>
    </header>

    <div class="body">
      {#if summary}
        {#if tab === "models"}
          <Models {summary} {refresh} onImport={importFiles} onSlicer={pickSlicerFiles} />
        {:else if tab === "bom"}
          <Bom project={summary.project} {refresh} />
        {:else}
          <Cost {summary} {refresh} />
        {/if}
      {/if}

      {#if showSettings && summary}
        <PrintSettingsPanel project={summary.project} {refresh} onClose={() => (showSettings = false)} />
      {/if}
    </div>

    {#if unmatched.length && summary}
      <SlicerAssign
        items={unmatched}
        files={summary.files.filter((f) => !isCad(f))}
        onclose={(changed) => {
          unmatched = [];
          if (changed) refresh();
        }}
      />
    {/if}

    {#if dragging}
      <div class="drop">
        <div class="drop-card">
          <Icon name="upload" size={28} />
          <strong>Drop to import into {summary?.project.name}</strong>
          <span class="muted">STL files or folders, or sliced G-code / 3MF for real weight and print time</span>
        </div>
      </div>
    {/if}
  </div>
{/if}

<style>
  .project {
    position: relative;
    height: 100%;
    display: grid;
    grid-template-rows: auto 1fr;
    min-height: 0;
  }
  .subbar {
    height: 48px;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 12px;
    border-bottom: 1px solid var(--border);
  }
  .crumb {
    color: var(--body);
    font-weight: 400;
  }
  .name {
    color: var(--ink);
    font-weight: 600;
    font-size: 14px;
    max-width: 280px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tabs {
    display: flex;
    align-self: stretch;
    margin-left: 14px;
    gap: 2px;
  }
  .tabs button {
    height: 100%;
    border: none;
    border-radius: 0;
    background: transparent;
    color: var(--body);
    padding: 0 10px;
    box-shadow: inset 0 -2px 0 transparent;
  }
  .tabs button:hover {
    color: var(--ink);
    background: transparent;
  }
  .tabs button.on {
    color: var(--ink);
    box-shadow: inset 0 -2px 0 var(--ink);
  }
  .count {
    font-family: var(--mono);
    font-size: 11px;
    padding: 0 6px;
    border-radius: 10px;
    background: var(--surface-2);
    color: var(--body);
  }
  .count.warn {
    background: var(--warn-soft);
    color: var(--warn);
  }
  button.active {
    background: var(--surface-2);
    border-color: var(--border-strong);
  }
  .body {
    position: relative;
    min-height: 0;
    overflow: hidden;
  }
  .drop {
    position: absolute;
    inset: 0;
    z-index: 50;
    display: grid;
    place-items: center;
    background: rgb(10 10 10 / 0.75);
    pointer-events: none;
    animation: fade 0.1s ease-out;
  }
  .drop-card {
    display: grid;
    justify-items: center;
    gap: 6px;
    padding: 36px 56px;
    border: 1.5px dashed var(--link);
    border-radius: 16px;
    background: var(--link-soft);
    color: var(--ink);
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
</style>
