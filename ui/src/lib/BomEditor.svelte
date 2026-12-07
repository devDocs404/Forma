<!-- Editable Pandora BOM: rename, plan/cancel, delete, add/edit/remove lines,
     import a KiCad/CSV BOM. Built projects are shown read-only (building
     deducts stock and is done in Pandora). -->
<script lang="ts">
  import { untrack, type Snippet } from "svelte";
  import type { BomLine, PandoraProject, Part } from "./api";
  import { computeBom } from "./bom";
  import BomImport from "./BomImport.svelte";
  import BomTable from "./BomTable.svelte";
  import { ago, money } from "./format";
  import PartPicker from "./PartPicker.svelte";
  import { confirmDialog, editBom, go, pandora } from "./stores.svelte";
  import Icon from "./ui/Icon.svelte";

  let {
    bom: project,
    ondeleted,
    actions,
  }: {
    bom: PandoraProject;
    ondeleted?: () => void;
    /** Extra header buttons (e.g. Unlink in a print project). */
    actions?: Snippet;
  } = $props();

  let units = $state(1);
  let renaming = $state(false);
  let nameDraft = $state("");
  let importing = $state(false);
  let menu = $state(false);
  let changing = $state<number | null>(null);

  // New line being staged at the bottom of the table.
  let newPart = $state<Part | null>(null);
  let newText = $state("");
  let newQty = $state(1);
  let newRef = $state("");
  let qtyInput: HTMLInputElement | undefined = $state();
  let pickerKey = $state(0);
  /** Focus the add-part search after adding a line (not on first render). */
  let focusPicker = $state(false);

  const editable = $derived(project.status !== "built");
  const result = $derived(pandora.snapshot ? computeBom(project, pandora.snapshot, units) : null);
  const lines = $derived(new Map(project.lines.map((l) => [l.id, l])));

  // Reset local state when switching BOMs (only project.id is tracked).
  $effect(() => {
    project.id;
    untrack(() => {
      units = 1;
      renaming = false;
      changing = null;
      clearNew();
    });
  });

  function clearNew(focus = false) {
    focusPicker = focus;
    newPart = null;
    newText = "";
    newQty = 1;
    newRef = "";
    pickerKey++;
  }

  async function rename() {
    const name = nameDraft.trim();
    renaming = false;
    if (!name || name === project.name) return;
    await editBom({ op: "updateProject", id: project.id, name, notes: project.notes }, "Renamed");
  }

  async function setStatus(status: "planned" | "cancelled") {
    menu = false;
    await editBom(
      { op: "setStatus", id: project.id, status },
      status === "planned" ? "BOM planned · stock reserved" : "BOM cancelled · reservations released",
    );
  }

  async function remove() {
    menu = false;
    const ok = await confirmDialog({
      title: `Delete “${project.name}”?`,
      message: `Its ${project.lines.length} line${project.lines.length === 1 ? "" : "s"} will be removed from Pandora and the stock it reserves is released. This can't be undone.`,
      confirmLabel: "Delete BOM",
      danger: true,
    });
    if (!ok) return;
    if ((await editBom({ op: "deleteProject", id: project.id }, "BOM deleted")) !== undefined) ondeleted?.();
  }

  function staged(part: Part | null, text: string) {
    newPart = part;
    newText = part ? "" : text;
    queueMicrotask(() => qtyInput?.select());
  }

  async function addLine() {
    if (!newPart && !newText.trim()) return;
    const ok = await editBom({
      op: "addLines",
      projectId: project.id,
      lines: [
        {
          partId: newPart?.id ?? null,
          rawText: newPart ? null : newText.trim(),
          refDes: newRef.trim() || null,
          requiredQty: Math.max(1, Math.round(newQty) || 1),
        },
      ],
    });
    if (ok !== undefined) clearNew(true);
  }

  async function update(line: BomLine, patch: Partial<BomLine>) {
    const next = { ...line, ...patch };
    if (
      next.requiredQty === line.requiredQty &&
      next.refDes === line.refDes &&
      next.partId === line.partId &&
      next.rawText === line.rawText
    )
      return;
    await editBom({
      op: "updateLine",
      id: line.id,
      line: { partId: next.partId, rawText: next.rawText, refDes: next.refDes, requiredQty: next.requiredQty },
    });
  }

  async function swapPart(line: BomLine, part: Part | null, text: string) {
    changing = null;
    await update(line, part ? { partId: part.id, rawText: null } : { partId: null, rawText: text || line.rawText });
  }
</script>

<div class="editor">
  <div class="head">
    <div class="title grow">
      <div class="row">
        {#if renaming}
          <!-- svelte-ignore a11y_autofocus -->
          <input
            class="rename"
            bind:value={nameDraft}
            autofocus
            onblur={rename}
            onkeydown={(e) => {
              if (e.key === "Enter") e.currentTarget.blur();
              if (e.key === "Escape") renaming = false;
            }}
          />
        {:else}
          <button
            class="name"
            disabled={!editable}
            title={editable ? "Rename" : ""}
            onclick={() => {
              nameDraft = project.name;
              renaming = true;
            }}><h1 class="truncate">{project.name}</h1></button
          >
        {/if}
        <span class="badge" class:link={project.status === "planned"} class:ok={project.status === "built"}>{project.status}</span>
        {#if pandora.saving}<span class="saving faint"><span class="spin"></span>Saving to Pandora…</span>{/if}
      </div>
      <div class="row sub faint">
        Updated {ago(project.updatedAt)}
        {#if project.status === "planned"}· stock reserved{:else if project.status === "cancelled"}· not reserving stock{:else}· built in Pandora, read-only{/if}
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
    {#if result}
      <div class="stat right"><span class="label">BOM cost{units > 1 ? ` ×${units}` : ""}</span><span class="value">{money(result.cost)}</span></div>
    {/if}

    <div class="row tools">
      {@render actions?.()}
      {#if editable}
        <button class="sm" onclick={() => (importing = true)}><Icon name="upload" size={13} /> Import</button>
        <div class="menu-wrap">
          <button class="sm icon" onclick={() => (menu = !menu)} aria-label="More actions"><Icon name="more" size={15} /></button>
          {#if menu}
            <div class="menu" role="menu">
              {#if project.status === "planned"}
                <button role="menuitem" onclick={() => setStatus("cancelled")}><Icon name="archive" size={13} /> Cancel (release stock)</button>
              {:else}
                <button role="menuitem" onclick={() => setStatus("planned")}><Icon name="refresh" size={13} /> Plan again (reserve stock)</button>
              {/if}
              <button role="menuitem" class="danger" onclick={remove}><Icon name="trash" size={13} /> Delete BOM</button>
            </div>
          {/if}
        </div>
      {/if}
    </div>
  </div>

  {#if !result}
    <p class="faint">Sync Pandora to load this BOM.</p>
  {:else if !editable}
    <div class="panel table-panel"><BomTable bom={result} {units} /></div>
  {:else}
    <div class="panel table-panel">
      <div class="scroll">
        <table>
          <thead>
            <tr>
              <th>Part</th>
              <th>Refs</th>
              <th class="num">Qty</th>
              <th class="num">Usable</th>
              <th>Stock</th>
              <th class="num">Unit</th>
              <th class="num">Line</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {#each result.rows as r (r.id)}
              {@const line = lines.get(r.id)!}
              <tr>
                <td class="part-cell">
                  {#if changing === r.id}
                    <div class="row">
                      <PartPicker compact autofocus initial={r.part ? "" : (line.rawText ?? "")} onpick={(p, t) => swapPart(line, p, t)} />
                      <button class="sm ghost" onclick={() => (changing = null)}>Cancel</button>
                    </div>
                  {:else}
                    <div class="part">
                      <button class="link-btn truncate" class:unmatched={!r.part} onclick={() => (changing = r.id)} title="Change part">
                        {r.label}
                      </button>
                      <span class="faint truncate">
                        {#if r.part}
                          {r.detail}{r.part.location ? ` · ${r.part.location}` : ""}
                          <button class="peek" onclick={() => go({ view: "parts", partId: r.part!.id })} title="Open in inventory"
                            ><Icon name="external" size={11} /></button
                          >
                        {:else}not stocked · click to match a part{/if}
                      </span>
                    </div>
                  {/if}
                </td>
                <td>
                  <input
                    class="cell mono"
                    value={line.refDes ?? ""}
                    placeholder="—"
                    onchange={(e) => update(line, { refDes: e.currentTarget.value.trim() || null })}
                    onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
                  />
                </td>
                <td class="num">
                  <input
                    class="cell qty"
                    type="number"
                    min="1"
                    value={line.requiredQty}
                    onchange={(e) => update(line, { requiredQty: Math.max(1, Math.round(Number(e.currentTarget.value)) || 1) })}
                    onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
                  />
                  {#if units > 1}<span class="times faint">×{units} = {r.required}</span>{/if}
                </td>
                <td class="num">{r.usable ?? "—"}</td>
                <td>
                  {#if !r.part}<span class="badge">Unstocked</span>
                  {:else if r.short > 0}<span class="badge danger">Short {r.short}</span>
                  {:else if r.part.lowStock}<span class="badge warn">OK · low</span>
                  {:else}<span class="badge ok">In stock</span>{/if}
                </td>
                <td class="num">{r.unitPrice != null ? money(r.unitPrice) : ""}</td>
                <td class="num">{r.lineCost != null ? money(r.lineCost) : "—"}</td>
                <td class="end">
                  <button
                    class="icon sm ghost del"
                    aria-label="Remove line"
                    onclick={() => editBom({ op: "removeLine", id: r.id }, "Line removed")}><Icon name="x" size={13} /></button
                  >
                </td>
              </tr>
            {/each}
            <tr class="add">
              <td class="part-cell">
                {#if newPart || newText}
                  <div class="row staged">
                    <span class="dot-new" class:text={!newPart}></span>
                    <span class="truncate">{newPart?.name ?? newText}</span>
                    {#if newPart}<span class="faint">{newPart.available} in stock</span>{/if}
                    <button class="icon sm ghost" aria-label="Clear" onclick={() => clearNew(true)}><Icon name="x" size={12} /></button>
                  </div>
                {:else}
                  {#key pickerKey}
                    <PartPicker compact autofocus={focusPicker} placeholder="Add a part: search name, value, LCSC…" onpick={staged} />
                  {/key}
                {/if}
              </td>
              <td>
                <input
                  class="cell mono"
                  bind:value={newRef}
                  placeholder="R1, R2"
                  onkeydown={(e) => e.key === "Enter" && addLine()}
                />
              </td>
              <td class="num">
                <input
                  class="cell qty"
                  type="number"
                  min="1"
                  bind:this={qtyInput}
                  bind:value={newQty}
                  onkeydown={(e) => e.key === "Enter" && addLine()}
                />
              </td>
              <td colspan="5" class="end">
                <button class="sm primary" disabled={(!newPart && !newText) || pandora.saving} onclick={addLine}>
                  <Icon name="plus" size={13} /> Add line
                </button>
              </td>
            </tr>
          </tbody>
          {#if result.rows.length}
            <tfoot>
              <tr>
                <td colspan="6" class="muted">
                  {result.rows.length} line{result.rows.length === 1 ? "" : "s"}
                  {#if result.shortLines}· <span class="warn">{result.shortLines} short</span>{/if}
                  {#if result.unpriced}· <span class="faint">{result.unpriced} without a ₹ price</span>{/if}
                </td>
                <td class="num total">{money(result.cost)}</td>
                <td></td>
              </tr>
            </tfoot>
          {/if}
        </table>
        {#if !result.rows.length}
          <div class="first faint">
            Search above to add parts one by one, or
            <button class="sm" onclick={() => (importing = true)}><Icon name="upload" size={13} /> import a KiCad / CSV BOM</button>
          </div>
        {/if}
      </div>
    </div>
  {/if}
</div>

{#if importing}
  <BomImport {project} onclose={() => (importing = false)} />
{/if}

<svelte:window onclick={(e) => menu && !(e.target as Element).closest(".menu-wrap") && (menu = false)} />

<style>
  .editor {
    height: 100%;
    min-height: 0;
    display: grid;
    grid-template-rows: auto 1fr;
    gap: 12px;
  }
  .head {
    display: flex;
    align-items: flex-end;
    gap: 22px;
  }
  .title {
    min-width: 0;
  }
  .name {
    height: auto;
    padding: 0 4px;
    margin-left: -4px;
    border: 1px solid transparent;
    background: transparent;
    min-width: 0;
    font-weight: inherit;
  }
  .name:hover:not(:disabled) {
    border-color: var(--border);
    background: var(--surface);
  }
  .name:disabled {
    opacity: 1;
    cursor: default;
  }
  .rename {
    font-size: 20px;
    font-weight: 600;
    height: 32px;
    width: min(420px, 100%);
  }
  .sub {
    margin-top: 4px;
    font-size: 12.5px;
  }
  .saving {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
  }
  .spin {
    width: 10px;
    height: 10px;
    border: 1.5px solid var(--faint);
    border-top-color: transparent;
    border-radius: 50%;
    animation: spin 0.7s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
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
  .tools {
    gap: 6px;
  }
  .menu-wrap {
    position: relative;
  }
  .menu {
    position: absolute;
    right: 0;
    top: calc(100% + 4px);
    z-index: 30;
    min-width: 220px;
    padding: 4px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 10px;
    box-shadow: 0 12px 32px rgb(0 0 0 / 0.45);
    display: grid;
  }
  .menu button {
    justify-content: flex-start;
    gap: 8px;
    border: none;
    background: transparent;
    font-weight: 400;
  }
  .menu button:hover {
    background: var(--surface-2);
  }
  .menu .danger {
    color: var(--danger);
  }
  .table-panel {
    min-height: 0;
    overflow: hidden;
  }
  .scroll {
    height: 100%;
    overflow: auto;
  }
  .part-cell {
    width: 38%;
    max-width: 380px;
  }
  .part {
    display: grid;
    line-height: 17px;
    min-width: 0;
  }
  .part .faint {
    font-size: 12px;
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .link-btn {
    height: auto;
    padding: 0;
    border: none;
    background: transparent;
    font-weight: 400;
    color: var(--ink);
    justify-content: flex-start;
    text-align: left;
  }
  .link-btn:hover {
    color: var(--link);
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .unmatched {
    font-style: italic;
    color: var(--body);
  }
  .peek {
    height: 16px;
    width: 16px;
    padding: 0;
    border: none;
    background: transparent;
    opacity: 0;
  }
  tr:hover .peek {
    opacity: 1;
  }
  .cell {
    height: 26px;
    width: 100%;
    min-width: 80px;
    border-color: transparent;
    background: transparent;
    font-size: 12.5px;
  }
  .cell:hover,
  .cell:focus {
    border-color: var(--border);
    background: var(--bg);
  }
  .cell.qty {
    width: 64px;
    min-width: 0;
    text-align: right;
  }
  .times {
    display: block;
    font-size: 11px;
  }
  .end {
    text-align: right;
  }
  .del {
    opacity: 0;
  }
  tr:hover .del,
  .del:focus-visible {
    opacity: 1;
  }
  .del:hover {
    color: var(--danger);
  }
  .add td {
    background: color-mix(in srgb, var(--surface) 60%, transparent);
  }
  .add .cell {
    border-color: var(--border);
    background: var(--bg);
  }
  .staged {
    gap: 8px;
    min-width: 0;
  }
  .dot-new {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ok);
    flex: none;
  }
  .dot-new.text {
    background: var(--faint);
  }
  .first {
    display: flex;
    gap: 8px;
    align-items: center;
    justify-content: center;
    padding: 28px;
  }
  tfoot td {
    position: sticky;
    bottom: 0;
    background: var(--surface);
    border-bottom: none;
    border-top: 1px solid var(--border);
  }
  .total {
    font-size: 14px;
    color: var(--ink);
  }
  .warn {
    color: var(--warn);
  }
</style>
