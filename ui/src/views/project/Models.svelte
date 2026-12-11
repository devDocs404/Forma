<script lang="ts">
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { api, type FileSummary, type ProjectSummary } from "../../lib/api";
  import { bytes, cm2, cm3, dims, duration, grams, int, matches, money } from "../../lib/format";
  import { quoteFor } from "../../lib/quote.svelte";
  import { modelTime } from "../../lib/slicer";
  import { confirmDialog, materialById, materials, toast, viewerPrefs } from "../../lib/stores.svelte";
  import Icon from "../../lib/ui/Icon.svelte";
  import Viewer from "../../lib/Viewer.svelte";
  import { wallCheck } from "../../lib/walls";
  import { isCad, openExternal } from "../../lib/cad";

  let {
    summary,
    refresh,
    onImport,
    onSlicer,
  }: {
    summary: ProjectSummary;
    refresh: () => Promise<void>;
    onImport: () => void;
    /** Load a slicer file for one model (or, without one, for the project). */
    onSlicer: (f?: FileSummary) => void;
  } = $props();

  const flow = $derived(quoteFor(summary).flowMm3s);

  let selected = $state<Set<number>>(new Set());
  let focused = $state<number | null>(null);
  let anchor: number | null = null;
  let query = $state("");
  type SortKey = "name" | "weight" | "cost" | "volume";
  let sortKey = $state<SortKey>("name");
  let sortAsc = $state(true);
  let searchEl = $state<HTMLInputElement>();
  let tableEl = $state<HTMLDivElement>();

  const value = (f: FileSummary, k: SortKey): number | string =>
    k === "name"
      ? f.name.toLowerCase()
      : k === "weight"
        ? (f.weightG ?? -1)
        : k === "cost"
          ? (f.supplierCost ?? -1)
          : (f.estimate?.geometricVolumeMm3 ?? -1);

  // CAD source files sit in their own list above the models and never mix with them.
  const models = $derived(summary.files.filter((f) => !isCad(f)));
  const cadFiles = $derived(
    summary.files.filter((f) => isCad(f) && matches(f.name, query)).sort((a, b) => a.name.localeCompare(b.name)),
  );
  let cadOpen = $state(true);

  async function removeCad(f: FileSummary) {
    const ok = await confirmDialog({
      title: `Remove ${f.name} from this project?`,
      message: "Only the project link is removed. The file stays on disk.",
      confirmLabel: "Remove",
      danger: true,
    });
    if (!ok) return;
    await api.removeFiles([f.id]);
    refresh();
  }

  const rows = $derived.by(() => {
    const list = models.filter((f) => matches(f.name, query));
    const dir = sortAsc ? 1 : -1;
    return list.sort((a, b) => {
      const va = value(a, sortKey),
        vb = value(b, sortKey);
      return va < vb ? -dir : va > vb ? dir : 0;
    });
  });

  // Auto-focus the first model so the viewer is never empty.
  $effect(() => {
    if (focused == null && rows.length) focused = rows[0].id;
    if (focused != null && !models.some((f) => f.id === focused)) focused = rows[0]?.id ?? null;
  });

  const current = $derived(models.find((f) => f.id === focused) ?? null);
  const currentMaterial = $derived(materialById(current?.effectiveMaterialId));
  const t = $derived(summary.totals);

  function sortBy(k: SortKey) {
    if (sortKey === k) sortAsc = !sortAsc;
    else {
      sortKey = k;
      sortAsc = k === "name";
    }
  }

  function select(id: number, e?: MouseEvent | KeyboardEvent) {
    const next = new Set(selected);
    if (e?.shiftKey && anchor != null) {
      const ids = rows.map((r) => r.id);
      const [a, b] = [ids.indexOf(anchor), ids.indexOf(id)].sort((x, y) => x - y);
      if (!e.ctrlKey) next.clear();
      ids.slice(a, b + 1).forEach((i) => next.add(i));
    } else if (e?.ctrlKey) {
      next.has(id) ? next.delete(id) : next.add(id);
      anchor = id;
    } else {
      next.clear();
      next.add(id);
      anchor = id;
    }
    selected = next;
    focused = id;
    queueMicrotask(() => tableEl?.querySelector(`[data-id="${id}"]`)?.scrollIntoView({ block: "nearest" }));
  }

  async function removeSelected() {
    const ids = selected.size ? [...selected] : focused != null ? [focused] : [];
    if (!ids.length) return;
    const ok = await confirmDialog({
      title: `Remove ${ids.length} model${ids.length > 1 ? "s" : ""} from this project?`,
      message: "Only the project link is removed. The STL files stay on disk.",
      confirmLabel: "Remove",
      danger: true,
    });
    if (!ok) return;
    await api.removeFiles(ids);
    selected = new Set();
    toast(`Removed ${ids.length} model${ids.length > 1 ? "s" : ""}`, "ok");
    refresh();
  }

  async function setQuantity(f: FileSummary, v: string) {
    const q = Math.round(Number(v));
    if (!Number.isFinite(q) || q < 1 || q === f.quantity) return;
    await api.setFileQuantity(f.id, q);
    refresh();
  }

  async function removeOne(f: FileSummary) {
    const ok = await confirmDialog({
      title: `Remove ${f.name} from this project?`,
      message: "Only the project link is removed. The file stays on disk.",
      confirmLabel: "Remove",
      danger: true,
    });
    if (!ok) return;
    await api.removeFiles([f.id]);
    selected.delete(f.id);
    selected = new Set(selected);
    toast(`Removed ${f.name}`, "ok");
    refresh();
  }

  async function setMaterial(f: FileSummary, v: string) {
    await api.setFileMaterial(f.id, v === "" ? null : Number(v));
    refresh();
  }

  async function setSlicer(f: FileSummary, v: string) {
    const g = v.trim() === "" ? null : Number(v);
    if (g === f.slicerWeightG || (g != null && !(g > 0))) return;
    await api.setSlicerWeight(f.id, g);
    refresh();
  }

  function onKey(e: KeyboardEvent) {
    const inField = (e.target as HTMLElement).closest("input, textarea, select");
    const k = e.key.toLowerCase();
    if (e.ctrlKey && k === "f") {
      e.preventDefault();
      searchEl?.focus();
      return;
    }
    if (inField) return;
    const i = rows.findIndex((r) => r.id === focused);
    if (e.key === "ArrowDown" && rows.length) {
      e.preventDefault();
      select(rows[Math.min(rows.length - 1, i + 1)].id, e);
    } else if (e.key === "ArrowUp" && rows.length) {
      e.preventDefault();
      select(rows[Math.max(0, i - 1)].id, e);
    } else if (e.ctrlKey && k === "a") {
      e.preventDefault();
      selected = new Set(rows.map((r) => r.id));
    } else if (e.key === "Delete") removeSelected();
    else if (e.key === "Escape") selected = new Set();
  }

  const walls = (f: FileSummary) => wallCheck(f.stats, summary.project.settings);
  const pct = (part: number, whole: number) => (whole > 0 ? (part / whole) * 100 : 0);
  const sizeOf = (f: FileSummary) =>
    f.stats ? f.stats.bboxMax.map((v, i) => (v - f.stats!.bboxMin[i]) * summary.project.settings.scale) : null;
</script>

<svelte:window onkeydown={onKey} />

{#if summary.files.length === 0}
  <div class="empty fade-in">
    <div class="icon-wrap"><Icon name="upload" size={20} /></div>
    <h2>Drop STL or CAD files here</h2>
    <p>
      Drag files or folders onto the window, or pick them. STL models are analysed in the background. STEP, 3MF and
      SCAD files are kept as CAD files, listed above the models and opened in your CAD app.
    </p>
    <div class="row">
      <button class="primary" onclick={onImport}><Icon name="upload" size={14} /> Import</button>
      <kbd>Ctrl O</kbd>
    </div>
  </div>
{:else}
  <div class="layout">
    <section class="list">
      <div class="list-tools">
        <div class="search">
          <Icon name="search" size={14} />
          <input bind:this={searchEl} bind:value={query} placeholder="Filter models  (Ctrl F)" />
        </div>
        <div class="grow"></div>
        {#if selected.size > 1}
          <span class="muted">{selected.size} selected</span>
          <button class="sm danger" onclick={removeSelected}><Icon name="trash" size={13} /> Remove</button>
        {/if}
      </div>

      <div class="cad-slot">{#if cadFiles.length}
        <div class="cad">
          <button class="cad-head ghost" onclick={() => (cadOpen = !cadOpen)} aria-expanded={cadOpen}>
            <span class="chev" class:open={cadOpen}><Icon name="chevronRight" size={13} /></span>
            CAD files <span class="count">{cadFiles.length}</span>
            <span class="faint hint">Design sources. Not analysed or priced.</span>
          </button>
          {#if cadOpen}
            <ul>
              {#each cadFiles as f (f.id)}
                <li>
                  <span class="fmt">{f.format.toUpperCase()}</span>
                  <div class="cell">
                    <span class="truncate fname" title={f.path}>{f.name}</span>
                    <span class="sub faint">
                      {#if f.status === "missing"}<span class="badge danger">Missing source</span>
                      {:else}{bytes(f.sizeBytes)}{/if}
                    </span>
                  </div>
                  <button class="sm" onclick={() => openExternal(f.id)} disabled={f.status === "missing"} title="Open in the app Windows uses for .{f.format} files">
                    <Icon name="external" size={13} /> Open in CAD
                  </button>
                  <button class="sm icon ghost" onclick={() => revealItemInDir(f.path)} title="Show in folder" aria-label="Show in folder"><Icon name="folder" size={14} /></button>
                  <button class="sm icon ghost" onclick={() => removeCad(f)} title="Remove from project" aria-label="Remove from project"><Icon name="x" size={14} /></button>
                </li>
              {/each}
            </ul>
          {/if}
        </div>
      {/if}</div>

      <div class="table" bind:this={tableEl}>
        <table>
          <thead>
            <tr>
              <th class="sortable" class:sorted={sortKey === "name"} onclick={() => sortBy("name")}>Model</th>
              <th class="num qty-h" title="Copies needed (e.g. 1 shell, 30 shelves)">Qty</th>
              <th>Material</th>
              <th class="num sortable" class:sorted={sortKey === "weight"} onclick={() => sortBy("weight")} title="Weight of one piece">Weight</th>
              <th class="num" title="Weight from your slicer: type it, or load the G-code / sliced 3MF">Slicer g</th>
              <th class="num" title="Print time per copy. From the slicer file, or ≈ estimated from volume and average flow">Time</th>
              <th class="num sortable" class:sorted={sortKey === "cost"} onclick={() => sortBy("cost")} title="Supplier price for all copies">Supplier</th>
              <th class="rm-h"><span class="sr">Remove</span></th>
            </tr>
          </thead>
          <tbody>
            {#each rows as f (f.id)}
              {@const m = materialById(f.effectiveMaterialId)}
              <tr
                data-id={f.id}
                class="clickable"
                class:selected={selected.has(f.id) || (selected.size === 0 && focused === f.id)}
                onclick={(e) => select(f.id, e)}
              >
                <td class="model"><div class="model-cell">
                  <span class="swatch" style:background={m?.color ?? "#555"}></span>
                  <div class="cell">
                    <span class="truncate fname" title={f.path}>{f.name}</span>
                    <span class="sub">
                      {#if f.status === "pending"}
                        <span class="badge warn"><span class="dot pulse"></span>Analysing</span>
                      {:else if f.status === "error"}
                        <span class="badge danger" title={f.error ?? ""}>Error</span><span class="faint truncate">{f.error}</span>
                      {:else if f.status === "missing"}
                        <span class="badge danger">Missing source</span>
                      {:else if sizeOf(f)}
                        <span class="faint mono">{dims(sizeOf(f)!)}</span>
                        {@const w = walls(f)}
                        {#if w.level === "thin"}
                          <span class="badge danger" title="{(w.belowMin * 100).toFixed(1)}% of the surface is under {summary.project.settings.minWallMm} mm">Thin walls</span>
                        {:else if w.level === "warn"}
                          <span class="badge warn" title="{(w.belowPreferred * 100).toFixed(1)}% of the surface is under {summary.project.settings.preferredWallMm} mm">Walls &lt; {summary.project.settings.preferredWallMm} mm</span>
                        {/if}
                      {/if}
                    </span>
                  </div>
                </div></td>
                <td class="num" onclick={(e) => e.stopPropagation()}>
                  <input
                    class="qty"
                    type="number"
                    min="1"
                    step="1"
                    value={f.quantity}
                    aria-label="Quantity of {f.name}"
                    onchange={(e) => setQuantity(f, e.currentTarget.value)}
                    onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
                  />
                </td>
                <td onclick={(e) => e.stopPropagation()}>
                  <select
                    class="mini"
                    value={f.materialId == null ? "" : String(f.materialId)}
                    onchange={(e) => setMaterial(f, e.currentTarget.value)}
                  >
                    <option value="">{materialById(summary.project.materialId)?.name ?? "None"} (default)</option>
                    {#each materials.list as mm}<option value={String(mm.id)}>{mm.name}</option>{/each}
                  </select>
                </td>
                <td class="num">
                  {#if f.weightG != null}
                    <span class:est={f.weightSource === "estimate"}>{grams(f.weightG)}</span>
                  {:else}<span class="faint">—</span>{/if}
                </td>
                <td class="num" onclick={(e) => e.stopPropagation()}>
                  <input
                    class="slicer"
                    type="number"
                    min="0"
                    step="0.1"
                    placeholder={f.estimate ? f.estimate.weightG.toFixed(1) : "—"}
                    value={f.slicerWeightG != null ? +f.slicerWeightG.toFixed(2) : ""}
                    aria-label="Slicer weight for {f.name}"
                    onchange={(e) => setSlicer(f, e.currentTarget.value)}
                    onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
                    title={f.slicerSource ?? ""}
                  />
                  <button class="icon sm ghost load" title="Load slicer file for {f.name}" aria-label="Load slicer file" onclick={() => onSlicer(f)}>
                    <Icon name="layers" size={12} />
                  </button>
                </td>
                <td class="num time">
                  {#if f.weightG != null}
                    {@const t = modelTime(f, flow)}
                    <span class:est={t.estimated} title={t.estimated ? "Estimated from volume ÷ average flow. Load the slicer file for the real time." : (f.slicerSource ?? "")}>{t.s ? duration(t.s) : "—"}</span>
                  {:else}<span class="faint">—</span>{/if}
                </td>
                <td class="num">
                  {#if f.supplierCost != null}
                    <span title={f.quantity > 1 ? `${money(f.supplierCost / f.quantity)} each × ${f.quantity}` : ""}>{money(f.supplierCost)}</span>
                  {:else if f.weightG != null}<span class="faint" title="No supplier rate for this material">no rate</span>
                  {:else}<span class="faint">—</span>{/if}
                </td>
                <td class="rm" onclick={(e) => e.stopPropagation()}>
                  <button class="icon sm ghost" title="Remove {f.name} from project" aria-label="Remove {f.name}" onclick={() => removeOne(f)}>
                    <Icon name="trash" size={13} />
                  </button>
                </td>
              </tr>
            {:else}
              <tr><td colspan="8" class="faint center">No models match “{query}”</td></tr>
            {/each}
          </tbody>
        </table>
      </div>

      <footer class="totals">
        <span class="muted">{t.files} models{t.pieces > t.files ? ` · ${t.pieces} pieces` : ""}</span>
        {#if t.pending}<span class="badge warn"><span class="dot pulse"></span>analysing {t.pending}</span>{/if}
        {#if t.missing}<span class="badge danger">{t.missing} missing</span>{/if}
        {#if t.errors}<span class="badge danger">{t.errors} errors</span>{/if}
        <div class="grow"></div>
        <span><span class="faint">Filament</span> <b class="mono">{grams(t.weightG)}</b></span>
        <span><span class="faint">Own spool</span> <b class="mono">{money(t.filamentCost)}</b></span>
        <span class="quote"><span class="faint">Supplier quote</span> <b class="mono">{money(t.supplierCost)}</b></span>
      </footer>
    </section>

    <aside class="inspector">
      <div class="viewer-wrap">
        <Viewer
          fileId={current?.status === "ready" ? current.id : null}
          color={currentMaterial?.color}
          walls={{
            minMm: summary.project.settings.minWallMm,
            preferredMm: summary.project.settings.preferredWallMm,
            scale: summary.project.settings.scale,
          }}
        />
      </div>
      {#if current}
        <div class="details fade-in">
          <div>
            <h2 class="truncate" title={current.name}>{current.name}</h2>
            <div class="path-row">
              <button class="path ghost sm" title="Show in folder" onclick={() => revealItemInDir(current.path)}>
                <Icon name="folder" size={12} /><span class="truncate">{current.path}</span>
              </button>
              <button class="sm ghost open-btn" onclick={() => openExternal(current.id)} title="Open in the app Windows uses for .{current.format} files">
                <Icon name="external" size={12} /> Open
              </button>
              <button class="sm ghost open-btn danger-text" onclick={() => removeOne(current)} title="Remove from project (file stays on disk)">
                <Icon name="trash" size={12} /> Remove
              </button>
            </div>
          </div>

          {#if current.error}<p class="err">{current.error}</p>{/if}

          {#if current.stats && current.estimate}
            {@const e = current.estimate}
            {@const sz = sizeOf(current)!}
            <div class="big">
              <div class="stat">
                <span class="label">{current.weightSource === "slicer" ? "Slicer weight" : "Estimated weight"}{current.quantity > 1 ? " · each" : ""}</span>
                <span class="value">{grams(current.weightG ?? e.weightG)}</span>
                {#if current.quantity > 1}<span class="sub">{grams((current.weightG ?? e.weightG) * current.quantity)} for {current.quantity}</span>{/if}
                {#if current.weightSource === "slicer"}
                  <span class="sub">estimate {grams(e.weightG)} · {((e.weightG / current.weightG! - 1) * 100).toFixed(1)}%</span>
                {/if}
              </div>
              <div class="stat">
                <span class="label">Supplier quote{current.quantity > 1 ? ` · ${current.quantity} pcs` : ""}</span>
                <span class="value">{current.supplierCost != null ? money(current.supplierCost) : "—"}</span>
                <span class="sub">
                  {currentMaterial ? `${currentMaterial.name} · ₹${currentMaterial.supplierRate}/g` : "no material"}
                  {#if current.quantity > 1 && current.supplierCost != null}· {money(current.supplierCost / current.quantity)} each{/if}
                </span>
              </div>
            </div>

            <div class="breakdown">
              <div class="stack" aria-hidden="true">
                <span class="c-shell" style:width="{pct(e.shellVolumeMm3, e.materialVolumeMm3)}%"></span>
                <span class="c-infill" style:width="{pct(e.infillVolumeMm3, e.materialVolumeMm3)}%"></span>
                <span class="c-overlap" style:width="{pct(e.overlapVolumeMm3, e.materialVolumeMm3)}%"></span>
                <span class="c-brim" style:width="{pct(e.adhesionVolumeMm3, e.materialVolumeMm3)}%"></span>
              </div>
              <div class="legend">
                <span><i class="c-shell"></i>Walls & skins <b class="mono">{cm3(e.shellVolumeMm3)}</b></span>
                <span><i class="c-infill"></i>Infill <b class="mono">{cm3(e.infillVolumeMm3)}</b></span>
                <span><i class="c-overlap"></i>Overlap <b class="mono">{cm3(e.overlapVolumeMm3)}</b></span>
                <span><i class="c-brim"></i>{summary.project.settings.adhesion === "skirt" ? "Skirt" : "Brim"} <b class="mono">{cm3(e.adhesionVolumeMm3)}</b></span>
              </div>
            </div>

            <div class="slicer-box">
              {#if current.slicerSource}
                {@const t = modelTime(current, flow)}
                <Icon name="layers" size={14} />
                <div class="grow two">
                  <span>{current.slicerSource}</span>
                  <span class="faint">{grams(current.slicerWeightG ?? 0)}{t.s ? ` · ${duration(t.s)}` : ""} per copy</span>
                </div>
                <button class="sm ghost" onclick={() => onSlicer(current)}>Replace</button>
              {:else}
                <Icon name="layers" size={14} />
                <span class="grow muted">Load the sliced G-code or 3MF for exact weight and print time.</span>
                <button class="sm" onclick={() => onSlicer(current)}>Load slicer file</button>
              {/if}
            </div>

            <h3>Geometry</h3>
            <div class="kv">
              <span>Size</span><span>{dims(sz)}</span>
              <span>Model volume</span><span>{cm3(e.geometricVolumeMm3)}</span>
              <span>Surface area</span><span>{cm2(current.stats.surfaceArea)}</span>
              <span>Triangles</span><span>{int(current.stats.triangles)}</span>
              <span>File</span><span>{bytes(current.sizeBytes)}</span>
            </div>
            {@const w = walls(current)}
            {#if w.level !== "unknown"}
              <h3 class="h-row">
                Wall thickness
                <button class="sm ghost show-walls" class:on={viewerPrefs.walls} onclick={() => (viewerPrefs.walls = !viewerPrefs.walls)}>
                  {viewerPrefs.walls ? "Hide on model" : "Show on model"}
                </button>
              </h3>
              <div class="kv">
                <span>Thinnest wall</span><span class:t-thin={w.minMm != null && w.minMm < summary.project.settings.minWallMm} class:t-warn={w.minMm != null && w.minMm >= summary.project.settings.minWallMm && w.minMm < summary.project.settings.preferredWallMm}>{w.minMm == null ? "over 3 mm" : `${w.minMm.toFixed(2)} mm`}</span>
                <span>Under {summary.project.settings.minWallMm} mm</span><span class:t-thin={w.level === "thin"}>{(w.belowMin * 100).toFixed(1)}% of surface</span>
                <span>Under {summary.project.settings.preferredWallMm} mm</span><span class:t-warn={w.belowPreferred >= 0.01}>{(w.belowPreferred * 100).toFixed(1)}% of surface</span>
              </div>
              {#if w.level === "thin"}
                <p class="warn-note"><Icon name="alert" size={13} /> Some walls are thinner than {summary.project.settings.minWallMm} mm. Thicken them in CAD before sending to the supplier.</p>
              {:else if w.level === "warn"}
                <p class="warn-note soft"><Icon name="alert" size={13} /> Some walls are under {summary.project.settings.preferredWallMm} mm. OK for the supplier, but {summary.project.settings.preferredWallMm} mm is preferred.</p>
              {/if}
            {/if}
            {#if current.stats.inverted}
              <p class="warn-note"><Icon name="alert" size={13} /> Normals look inverted. Volume is still correct.</p>
            {/if}
            <p class="note">
              Model volume is the solid geometry. Weight is the estimated filament, including walls, infill, overlap and adhesion.
              Supports aren't included. Type the slicer's weight, or load its G-code / sliced 3MF for the exact weight and print time.
            </p>
          {/if}
        </div>
      {/if}
    </aside>
  </div>
{/if}

<style>
  .layout {
    height: 100%;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 380px;
    min-height: 0;
  }
  .list {
    display: grid;
    grid-template-rows: auto auto 1fr auto;
    min-width: 0;
    min-height: 0;
  }
  .cad-slot {
    min-height: 0;
  }
  .cad {
    border-top: 1px solid var(--border);
    max-height: 40vh;
    overflow: auto;
  }
  .cad-head {
    width: 100%;
    justify-content: flex-start;
    gap: 8px;
    border-radius: 0;
    padding: 8px 12px;
    font-size: 12px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--body);
  }
  .cad-head .hint {
    text-transform: none;
    letter-spacing: 0;
    font-weight: 400;
    margin-left: 4px;
  }
  .chev {
    display: inline-flex;
    transition: transform 0.12s;
  }
  .chev.open {
    transform: rotate(90deg);
  }
  .count {
    font-family: var(--mono);
    font-size: 11px;
    padding: 0 6px;
    border-radius: 10px;
    background: var(--surface-2);
  }
  .cad ul {
    list-style: none;
    margin: 0;
    padding: 0 0 6px;
  }
  .cad li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 12px 6px 14px;
    min-width: 0;
  }
  .cad li:hover {
    background: var(--surface);
  }
  .cad .cell {
    flex: 1;
    min-width: 0;
    display: grid;
  }
  .fmt {
    font-family: var(--mono);
    font-size: 10.5px;
    font-weight: 600;
    width: 44px;
    text-align: center;
    padding: 3px 0;
    border-radius: 4px;
    background: var(--surface-2);
    color: var(--body);
    flex: none;
  }
  .path-row {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
  }
  .path-row .path {
    flex: 1;
  }
  .open-btn {
    flex: none;
    margin-top: 2px;
  }
  .list-tools {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px;
  }
  .search {
    width: 260px;
  }
  .table {
    overflow: auto;
    border-top: 1px solid var(--border);
  }
  td.model {
    height: 52px;
    width: 100%;
    max-width: 0;
  }
  .model-cell {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .cell {
    display: grid;
    min-width: 0;
    line-height: 18px;
  }
  .fname {
    font-weight: 500;
  }
  .sub {
    display: flex;
    gap: 6px;
    align-items: center;
    font-size: 12px;
    min-width: 0;
  }
  .sub .mono {
    font-size: 11.5px;
  }
  .h-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .show-walls {
    text-transform: none;
    letter-spacing: 0;
    font-weight: 500;
  }
  .show-walls.on {
    color: var(--ink);
  }
  input.qty {
    width: 56px;
    height: 28px;
    text-align: right;
    font-family: var(--mono);
    font-size: 12.5px;
    background: transparent;
    border-color: transparent;
    padding: 0 6px;
  }
  tr:hover input.qty,
  input.qty:focus {
    border-color: var(--border);
    background: var(--bg);
  }
  .qty-h {
    width: 64px;
  }
  .rm-h,
  td.rm {
    width: 34px;
    padding-left: 0;
    padding-right: 6px;
  }
  td.rm button {
    opacity: 0;
  }
  tr:hover td.rm button,
  td.rm button:focus-visible {
    opacity: 1;
  }
  td.rm button:hover,
  .danger-text:hover {
    color: var(--danger);
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }
  select.mini {
    height: 28px;
    font-size: 12.5px;
    max-width: 170px;
    background: transparent;
    border-color: transparent;
  }
  tr:hover select.mini,
  select.mini:focus {
    border-color: var(--border);
    background: var(--bg);
  }
  .est::before {
    content: "~";
    color: var(--faint);
  }
  .load {
    width: 22px;
    height: 22px;
    margin-left: 2px;
    opacity: 0;
    vertical-align: middle;
  }
  tr:hover .load,
  .load:focus-visible {
    opacity: 1;
  }
  .time {
    white-space: nowrap;
    font-size: 12.5px;
  }
  .slicer-box {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--surface);
    font-size: 12.5px;
  }
  .slicer-box .two {
    display: grid;
    min-width: 0;
    line-height: 17px;
  }
  input.slicer {
    width: 74px;
    height: 28px;
    text-align: right;
    background: transparent;
    border-color: transparent;
  }
  tr:hover input.slicer,
  input.slicer:focus,
  input.slicer:not(:placeholder-shown) {
    border-color: var(--border);
    background: var(--bg);
  }
  input.slicer::placeholder {
    color: #3c3c3c;
  }
  .center {
    text-align: center;
  }
  .pulse {
    animation: pulse 1.2s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.3;
    }
  }
  .totals {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 10px 14px;
    border-top: 1px solid var(--border);
    background: var(--surface);
    font-size: 12.5px;
  }
  .totals b {
    font-weight: 500;
    margin-left: 4px;
  }
  .quote b {
    color: var(--ink);
    font-size: 14px;
  }
  .inspector {
    border-left: 1px solid var(--border);
    overflow: hidden auto;
    min-height: 0;
    min-width: 0;
  }
  .viewer-wrap {
    height: 320px;
    border-bottom: 1px solid var(--border);
  }
  .details {
    padding: 16px;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
  }
  .details > * {
    min-width: 0;
  }
  .path {
    max-width: 100%;
    min-width: 0;
    overflow: hidden;
    margin: 2px 0 0 -8px;
    color: var(--faint);
    font-weight: 400;
    font-size: 11.5px;
    justify-content: flex-start;
  }
  .err {
    color: var(--danger);
    margin: 0;
  }
  .big {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .breakdown {
    display: grid;
    gap: 10px;
  }
  .stack {
    display: flex;
    height: 8px;
    border-radius: 4px;
    overflow: hidden;
    background: var(--surface-2);
    gap: 1px;
  }
  .legend {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px 12px;
    font-size: 12px;
    color: var(--body);
  }
  .legend span {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .legend b {
    margin-left: auto;
    font-weight: 400;
    color: var(--ink);
    font-size: 11.5px;
  }
  .legend i {
    width: 8px;
    height: 8px;
    border-radius: 2px;
  }
  .c-shell {
    background: #5aa9e6;
  }
  .c-infill {
    background: #8b7cf6;
  }
  .c-overlap {
    background: #f5a623;
  }
  .c-brim {
    background: #4ade80;
  }
  .t-thin {
    color: var(--danger);
  }
  .t-warn {
    color: var(--warn);
  }
  .warn-note.soft {
    color: var(--muted, var(--body));
  }
  .warn-note {
    display: flex;
    gap: 6px;
    align-items: center;
    margin: 0;
    font-size: 12px;
    color: var(--warn);
  }
</style>
