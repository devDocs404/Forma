<script lang="ts">
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import {
    api,
    onFileUpdated,
    type FileSummary,
    type Material,
    type PrintSettings,
    type ProjectSummary,
  } from "../lib/api";
  import { bytes, cm2, cm3, grams, int, mm, money } from "../lib/format";
  import Viewer from "../lib/Viewer.svelte";

  let { id, onClose }: { id: number; onClose: () => void } = $props();

  let summary = $state<ProjectSummary | null>(null);
  let materials = $state<Material[]>([]);
  let selected = $state<Set<number>>(new Set());
  let focused = $state<number | null>(null);
  let lastClicked: number | null = null;
  let query = $state("");
  let formatFilter = $state("all");
  type SortKey = "name" | "status" | "size" | "volume" | "weight" | "cost";
  let sortKey = $state<SortKey>("name");
  let sortAsc = $state(true);
  let dragging = $state(false);
  let settings = $state<PrintSettings | null>(null);
  let materialId = $state<number | null>(null);
  let tab = $state<"details" | "settings" | "summary">("details");
  let searchInput: HTMLInputElement;

  async function refresh() {
    summary = await api.projectSummary(id);
    if (!settings) {
      settings = { ...summary.project.settings };
      materialId = summary.project.materialId;
    }
  }

  // Coalesce bursts of file-updated events into one summary refresh.
  let refreshTimer: ReturnType<typeof setTimeout> | undefined;
  const scheduleRefresh = () => {
    clearTimeout(refreshTimer);
    refreshTimer = setTimeout(refresh, 120);
  };

  onMount(() => {
    refresh();
    api.listMaterials().then((m) => (materials = m));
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
      clearTimeout(refreshTimer);
      unlisten.forEach((u) => u.then((f) => f()));
    };
  });

  async function importPaths(paths: string[]) {
    if (paths.length === 0) return;
    await api.importPaths(id, paths);
    await refresh();
  }

  async function importFiles() {
    const r = await open({
      multiple: true,
      filters: [{ name: "3D models", extensions: ["stl"] }],
    });
    if (r) importPaths(Array.isArray(r) ? r : [r]);
  }

  async function importFolder() {
    const r = await open({ directory: true, multiple: false });
    if (typeof r === "string") importPaths([r]);
  }

  async function recheck() {
    await api.checkFiles(id);
    await refresh();
  }

  async function removeSelected() {
    if (selected.size === 0) return;
    const n = selected.size;
    if (!confirm(`Remove ${n} file${n > 1 ? "s" : ""} from this project?\n\nThe files on disk are not deleted.`)) return;
    await api.removeFiles([...selected]);
    if (focused != null && selected.has(focused)) focused = null;
    selected = new Set();
    refresh();
  }

  async function setFileMaterial(f: FileSummary, value: string) {
    await api.setFileMaterial(f.id, value === "" ? null : Number(value));
    refresh();
  }

  // Debounced save of project print settings.
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  function settingsChanged() {
    clearTimeout(saveTimer);
    saveTimer = setTimeout(async () => {
      if (!settings) return;
      await api.setProjectSettings(id, materialId, $state.snapshot(settings));
      refresh();
    }, 250);
  }

  const formats = $derived([...new Set(summary?.files.map((f) => f.format) ?? [])].sort());
  const sortValue = (f: FileSummary, k: SortKey): number | string => {
    switch (k) {
      case "name": return f.name.toLowerCase();
      case "status": return f.status;
      case "size": return f.sizeBytes;
      case "volume": return f.stats?.volume ?? -1;
      case "weight": return f.estimate?.weightG ?? -1;
      case "cost": return f.estimate?.cost ?? -1;
    }
  };
  const rows = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const list = (summary?.files ?? []).filter(
      (f) => (formatFilter === "all" || f.format === formatFilter) && (!q || f.name.toLowerCase().includes(q)),
    );
    const dir = sortAsc ? 1 : -1;
    return list.sort((a, b) => {
      const va = sortValue(a, sortKey), vb = sortValue(b, sortKey);
      return va < vb ? -dir : va > vb ? dir : 0;
    });
  });
  const current = $derived(summary?.files.find((f) => f.id === focused) ?? null);
  const materialById = $derived(new Map(materials.map((m) => [m.id, m])));
  const largest = $derived(
    summary?.files.filter((f) => f.stats).sort((a, b) => b.stats!.volume - a.stats!.volume) ?? [],
  );

  function sortBy(k: SortKey) {
    if (sortKey === k) sortAsc = !sortAsc;
    else {
      sortKey = k;
      sortAsc = k === "name" || k === "status";
    }
  }

  function clickRow(e: MouseEvent, f: FileSummary) {
    const next = new Set(selected);
    if (e.shiftKey && lastClicked != null) {
      const ids = rows.map((r) => r.id);
      const [a, b] = [ids.indexOf(lastClicked), ids.indexOf(f.id)].sort((x, y) => x - y);
      if (!e.ctrlKey) next.clear();
      ids.slice(a, b + 1).forEach((i) => next.add(i));
    } else if (e.ctrlKey) {
      next.has(f.id) ? next.delete(f.id) : next.add(f.id);
      lastClicked = f.id;
    } else {
      next.clear();
      next.add(f.id);
      lastClicked = f.id;
    }
    selected = next;
    focused = f.id;
    tab = "details";
  }

  function onKey(e: KeyboardEvent) {
    const inField = (e.target as HTMLElement).closest("input, textarea, select");
    const key = e.key.toLowerCase();
    if (e.ctrlKey && key === "o") { e.preventDefault(); importFiles(); }
    else if (e.ctrlKey && key === "f") { e.preventDefault(); searchInput?.focus(); }
    else if (e.key === "F5") { e.preventDefault(); recheck(); }
    else if (inField) return;
    else if (e.ctrlKey && key === "a") { e.preventDefault(); selected = new Set(rows.map((r) => r.id)); }
    else if (e.key === "Delete") removeSelected();
    else if (e.key === "Escape") { selected = new Set(); focused = null; }
  }

  const sizeOf = (f: FileSummary) => {
    if (!f.stats) return null;
    const s = summary!.project.settings.scale;
    return f.stats.bboxMax.map((v, i) => (v - f.stats!.bboxMin[i]) * s);
  };
</script>

<svelte:window onkeydown={onKey} />

<div class="ws" class:dragging>
  <header>
    <button onclick={onClose} title="Back to projects">←</button>
    <h1>{summary?.project.name ?? "…"}</h1>
    <div class="grow"></div>
    <input bind:this={searchInput} placeholder="Search files (Ctrl+F)" bind:value={query} />
    <select bind:value={formatFilter}>
      <option value="all">All formats</option>
      {#each formats as f}<option value={f}>.{f}</option>{/each}
    </select>
    <button onclick={recheck} title="Detect missing/modified files and re-analyse (F5)">Re-check</button>
    <button onclick={importFolder}>Import folder</button>
    <button class="primary" onclick={importFiles} title="Ctrl+O">Import files</button>
  </header>

  <section class="table card">
    <table>
      <thead>
        <tr>
          <th onclick={() => sortBy("name")}>Name</th>
          <th onclick={() => sortBy("status")}>Status</th>
          <th class="num" onclick={() => sortBy("size")}>Size</th>
          <th class="num" onclick={() => sortBy("volume")}>Model volume</th>
          <th class="num" onclick={() => sortBy("weight")}>Est. weight</th>
          <th class="num" onclick={() => sortBy("cost")}>Est. cost</th>
          <th>Material</th>
        </tr>
      </thead>
      <tbody>
        {#each rows as f (f.id)}
          <tr class:selected={selected.has(f.id)} onclick={(e) => clickRow(e, f)}>
            <td title={f.path}>{f.name}</td>
            <td><span class="badge {f.status}" title={f.error ?? ""}>{f.status}</span></td>
            <td class="num">{bytes(f.sizeBytes)}</td>
            <td class="num">{f.stats ? cm3(f.estimate!.geometricVolumeMm3) : "—"}</td>
            <td class="num">{f.estimate ? grams(f.estimate.weightG) : "—"}</td>
            <td class="num">{f.estimate ? money(f.estimate.cost) : "—"}</td>
            <td onclick={(e) => e.stopPropagation()}>
              <select
                value={f.materialId == null ? "" : String(f.materialId)}
                onchange={(e) => setFileMaterial(f, e.currentTarget.value)}
              >
                <option value="">Project default</option>
                {#each materials as m}<option value={String(m.id)}>{m.name}</option>{/each}
              </select>
            </td>
          </tr>
        {:else}
          <tr>
            <td colspan="7" class="empty muted">
              Drop STL files or folders here, or use <b>Import files</b> (Ctrl+O).
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </section>

  <aside class="card side">
    <div class="tabs">
      <button class:active={tab === "details"} onclick={() => (tab = "details")}>Model</button>
      <button class:active={tab === "settings"} onclick={() => (tab = "settings")}>Print settings</button>
      <button class:active={tab === "summary"} onclick={() => (tab = "summary")}>Summary</button>
    </div>

    {#if tab === "details"}
      <div class="viewer">
        <Viewer
          fileId={current?.status === "ready" ? current.id : null}
          color={current?.effectiveMaterialId != null ? materialById.get(current.effectiveMaterialId)?.color : undefined}
        />
      </div>
      {#if current}
        <h2 class="fname" title={current.path}>{current.name}</h2>
        {#if current.error}<p class="err">{current.error}</p>{/if}
        {#if current.stats && current.estimate}
          {@const sz = sizeOf(current)!}
          <h3>Geometry</h3>
          <div class="kv">
            <span>Dimensions (X × Y × Z)</span><span>{sz.map((v) => v.toFixed(2)).join(" × ")} mm</span>
            <span>Triangles</span><span>{int(current.stats.triangles)}</span>
            <span>Vertices</span><span>{int(current.stats.vertices)}</span>
            <span>Surface area</span><span>{cm2(current.stats.surfaceArea)}</span>
            <span>Geometric volume</span><span>{cm3(current.estimate.geometricVolumeMm3)}</span>
          </div>
          {#if current.stats.inverted}<p class="note warn">Normals look inverted (negative signed volume).</p>{/if}
          <h3>Estimated print material</h3>
          <div class="kv">
            <span>Shell (walls, top/bottom)</span><span>{cm3(current.estimate.shellVolumeMm3)}</span>
            <span>Infill</span><span>{cm3(current.estimate.infillVolumeMm3)}</span>
            <span>Material volume</span><span>{cm3(current.estimate.materialVolumeMm3)}</span>
            <span>Weight</span><span><b>{grams(current.estimate.weightG)}</b></span>
            <span>Cost</span><span><b>{money(current.estimate.cost)}</b></span>
          </div>
          <p class="note">
            Approximation from geometry and print settings. Supports, brim, purge and infill pattern are not
            included. Use the calibration factor to match your slicer.
          </p>
        {/if}
      {/if}
    {:else if tab === "settings" && settings}
      <div class="form">
        <label>Default material
          <select bind:value={materialId} onchange={settingsChanged}>
            <option value={null}>(none)</option>
            {#each materials as m}<option value={m.id}>{m.name} · {m.density} g/cm³</option>{/each}
          </select>
        </label>
        <label>Infill % <input type="number" min="0" max="100" step="1" bind:value={settings.infillPercent} oninput={settingsChanged} /></label>
        <label>Wall count <input type="number" min="0" step="1" bind:value={settings.wallCount} oninput={settingsChanged} /></label>
        <label>Nozzle Ø (mm) <input type="number" min="0.1" step="0.05" bind:value={settings.nozzleDiameterMm} oninput={settingsChanged} /></label>
        <label>Layer height (mm) <input type="number" min="0.04" step="0.02" bind:value={settings.layerHeightMm} oninput={settingsChanged} /></label>
        <label>Top layers <input type="number" min="0" step="1" bind:value={settings.topLayers} oninput={settingsChanged} /></label>
        <label>Bottom layers <input type="number" min="0" step="1" bind:value={settings.bottomLayers} oninput={settingsChanged} /></label>
        <label>Scale (1 = 100 %) <input type="number" min="0.01" step="0.05" bind:value={settings.scale} oninput={settingsChanged} /></label>
        <label>Calibration factor <input type="number" min="0" step="0.01" bind:value={settings.calibrationFactor} oninput={settingsChanged} /></label>
      </div>
      <p class="note">
        Applies to every file in this project. Per-file material can be overridden in the table. Estimates
        update instantly from cached geometry; no files are re-read.
      </p>
    {:else if tab === "summary" && summary}
      <h3>Files</h3>
      <div class="kv">
        <span>Total</span><span>{summary.totalFiles}</span>
        <span>Analysed</span><span>{summary.analyzedFiles}</span>
        <span>Pending</span><span>{summary.pendingFiles}</span>
        <span>Errors</span><span>{summary.errorFiles}</span>
        <span>Missing source</span><span>{summary.missingFiles}</span>
      </div>
      <h3>Totals</h3>
      <div class="kv">
        <span>Geometric volume</span><span>{cm3(summary.totalVolumeMm3)}</span>
        <span>Est. filament</span><span>{grams(summary.totalWeightG)}</span>
        <span>Est. cost</span><span>{money(summary.totalCost)}</span>
      </div>
      <h3>By material</h3>
      <div class="kv">
        {#each summary.byMaterial as m}
          <span><i class="swatch" style:background={m.color}></i>{m.name} ({m.files})</span>
          <span>{grams(m.weightG)} · {money(m.cost)}</span>
        {/each}
      </div>
      {#if largest.length > 1}
        <h3>Extremes</h3>
        <div class="kv">
          <span>Largest</span><span>{largest[0].name}</span>
          <span>Smallest</span><span>{largest[largest.length - 1].name}</span>
        </div>
      {/if}
    {/if}
  </aside>

  <footer>
    <span>{summary?.totalFiles ?? 0} files</span>
    {#if summary && summary.pendingFiles > 0}<span class="badge pending">analysing {summary.pendingFiles}…</span>{/if}
    {#if selected.size > 1}<span class="muted">{selected.size} selected</span>{/if}
    <div class="grow"></div>
    <span>Est. weight <b>{grams(summary?.totalWeightG ?? 0)}</b></span>
    <span>Est. cost <b>{money(summary?.totalCost ?? 0)}</b></span>
  </footer>

  {#if dragging}<div class="drop">Drop to import into “{summary?.project.name}”</div>{/if}
</div>

<style>
  .ws {
    position: relative;
    height: 100%;
    display: grid;
    grid-template-columns: 1fr 380px;
    grid-template-rows: auto 1fr auto;
    grid-template-areas: "head head" "table side" "foot foot";
    gap: 10px;
    padding: 14px 16px;
  }
  header {
    grid-area: head;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .grow {
    flex: 1;
  }
  .table {
    grid-area: table;
    padding: 0;
    overflow: auto;
    min-height: 0;
  }
  .table select {
    padding: 1px 4px;
    font-size: 12px;
  }
  .empty {
    text-align: center;
    padding: 60px 0;
    white-space: normal;
  }
  .side {
    grid-area: side;
    overflow: auto;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .tabs {
    display: flex;
    gap: 4px;
  }
  .tabs button {
    flex: 1;
    padding: 4px;
    font-size: 12px;
  }
  .tabs button.active {
    border-color: var(--accent);
  }
  .viewer {
    height: 300px;
    flex-shrink: 0;
  }
  .fname {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .form {
    display: grid;
    gap: 8px;
  }
  .form label {
    display: grid;
    grid-template-columns: 1fr 150px;
    align-items: center;
    gap: 8px;
    color: var(--muted);
  }
  .err {
    color: var(--danger);
    margin: 0;
  }
  .warn {
    color: var(--warn);
  }
  footer {
    grid-area: foot;
    display: flex;
    gap: 16px;
    align-items: center;
    padding: 8px 12px;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
  }
  .drop {
    position: absolute;
    inset: 8px;
    border: 2px dashed var(--accent);
    border-radius: 12px;
    background: #5aa9e622;
    display: grid;
    place-items: center;
    font-size: 18px;
    pointer-events: none;
  }
</style>
