<script lang="ts">
  import { api, type Material } from "../../lib/api";
  import { costPerGram, money } from "../../lib/format";
  import { confirmDialog, loadMaterials, materials, toast } from "../../lib/stores.svelte";
  import Icon from "../../lib/ui/Icon.svelte";

  let editing = $state<Material | null>(null);

  const blank = (): Material => ({
    id: 0,
    name: "",
    kind: "PLA",
    brand: "",
    color: "#cccccc",
    density: 1.24,
    spoolWeightG: 1000,
    spoolPrice: 1100,
    remainingG: 1000,
    supplierRate: 0,
    isDefault: false,
  });

  async function save() {
    if (!editing || !editing.name.trim()) return;
    const saved = await api.saveMaterial($state.snapshot(editing));
    toast(`Saved ${saved.name}`, "ok");
    editing = null;
    loadMaterials();
  }

  async function quickRate(m: Material, value: string) {
    const rate = Math.max(0, Number(value) || 0);
    if (rate === m.supplierRate) return;
    await api.saveMaterial({ ...m, supplierRate: rate });
    await loadMaterials();
    toast(`${m.name}: supplier rate ₹${rate}/g`, "ok");
  }

  async function remove(m: Material) {
    const ok = await confirmDialog({
      title: `Delete ${m.name}?`,
      message: "Projects and files using it will have no material until you pick another.",
      confirmLabel: "Delete",
      danger: true,
    });
    if (!ok) return;
    await api.deleteMaterial(m.id);
    editing = null;
    loadMaterials();
  }

  async function makeDefault(m: Material) {
    await api.saveMaterial({ ...m, isDefault: true });
    loadMaterials();
  }

  const kinds = ["PLA", "PLA+", "PETG", "ABS", "ASA", "TPU", "Nylon", "PC", "Other"];
</script>

<div class="page" class:with-drawer={editing}>
  <div class="main">
    <div class="intro">
      <div>
        <h1>Materials & rates</h1>
        <p class="muted">
          <b>Supplier ₹/g</b> is what your print supplier charges, used for every quote.
          <b>Own ₹/g</b> comes from your spool price, for printing yourself.
        </p>
      </div>
      <button class="primary" onclick={() => (editing = blank())}><Icon name="plus" size={14} /> New material</button>
    </div>

    <div class="panel table-wrap">
      <table>
        <thead>
          <tr>
            <th>Material</th>
            <th>Type</th>
            <th class="num">Density</th>
            <th class="num">Spool</th>
            <th class="num">Own ₹/g</th>
            <th class="num rate-col">Supplier ₹/g</th>
            <th class="num">On hand</th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {#each materials.list as m (m.id)}
            <tr class="clickable" class:selected={editing?.id === m.id} onclick={() => (editing = { ...m })}>
              <td>
                <div class="row">
                  <span class="swatch" style:background={m.color}></span>
                  <span class="name">{m.name}</span>
                  {#if m.brand}<span class="faint">{m.brand}</span>{/if}
                  {#if m.isDefault}<span class="badge link">Default</span>{/if}
                </div>
              </td>
              <td class="muted">{m.kind}</td>
              <td class="num">{m.density.toFixed(2)}</td>
              <td class="num muted">{money(m.spoolPrice)} / {m.spoolWeightG} g</td>
              <td class="num">₹{costPerGram(m).toFixed(2)}</td>
              <td class="num rate-col" onclick={(e) => e.stopPropagation()}>
                <div class="rate-input">
                  <span class="faint">₹</span>
                  <input
                    type="number"
                    min="0"
                    step="0.5"
                    value={m.supplierRate || ""}
                    placeholder="—"
                    aria-label="{m.name} supplier rate per gram"
                    onchange={(e) => quickRate(m, e.currentTarget.value)}
                    onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
                  />
                </div>
              </td>
              <td class="num muted">{m.remainingG} g</td>
              <td class="actions">
                {#if !m.isDefault}
                  <button class="sm ghost" onclick={(e) => (e.stopPropagation(), makeDefault(m))}>Make default</button>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <p class="note">Densities: PLA 1.24 · PETG 1.27 · ABS 1.04 · ASA 1.07 · TPU 1.21 · Nylon 1.14 g/cm³. Edit spool prices to match what you pay.</p>
  </div>

  {#if editing}
    <aside class="drawer fade-in">
      <div class="drawer-head">
        <h2>{editing.id ? "Edit material" : "New material"}</h2>
        <button class="sm icon ghost" onclick={() => (editing = null)} aria-label="Close"><Icon name="x" /></button>
      </div>
      <div class="form">
        <label><span>Name</span><input bind:value={editing.name} placeholder="e.g. eSun PLA+ Black" /></label>
        <div class="two">
          <label><span>Type</span><select bind:value={editing.kind}>{#each kinds as k}<option>{k}</option>{/each}</select></label>
          <label><span>Colour</span><input type="color" bind:value={editing.color} /></label>
        </div>
        <label><span>Brand</span><input bind:value={editing.brand} placeholder="Optional" /></label>
        <label><span>Density (g/cm³)</span><input type="number" step="0.01" min="0.5" bind:value={editing.density} /></label>
        <h3>Supplier</h3>
        <label><span>Supplier rate (₹ per gram)</span><input type="number" step="0.5" min="0" bind:value={editing.supplierRate} /></label>
        <h3>Own spool</h3>
        <div class="two">
          <label><span>Spool price (₹)</span><input type="number" step="50" min="0" bind:value={editing.spoolPrice} /></label>
          <label><span>Spool weight (g)</span><input type="number" step="50" min="1" bind:value={editing.spoolWeightG} /></label>
        </div>
        <label><span>On hand (g)</span><input type="number" step="10" min="0" bind:value={editing.remainingG} /></label>
        <label class="check"><input type="checkbox" bind:checked={editing.isDefault} /> Default for new projects</label>
      </div>
      <div class="drawer-foot">
        {#if editing.id}
          <button class="danger" onclick={() => remove(editing!)}><Icon name="trash" size={14} /></button>
        {/if}
        <div class="grow"></div>
        <button onclick={() => (editing = null)}>Cancel</button>
        <button class="primary" onclick={save} disabled={!editing.name.trim()}>Save</button>
      </div>
    </aside>
  {/if}
</div>

<style>
  .page {
    height: 100%;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
  }
  .page.with-drawer {
    grid-template-columns: minmax(0, 1fr) 340px;
  }
  .main {
    overflow: auto;
    padding: 20px;
    display: grid;
    gap: 14px;
    align-content: start;
  }
  .intro {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
  }
  .intro p {
    margin: 4px 0 0;
    max-width: 640px;
  }
  .intro b {
    color: var(--ink);
    font-weight: 500;
  }
  .table-wrap {
    overflow: auto;
  }
  .name {
    font-weight: 500;
  }
  .rate-col {
    background: color-mix(in srgb, var(--link) 4%, transparent);
  }
  th.rate-col {
    color: var(--ink);
  }
  .rate-input {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .rate-input input {
    width: 70px;
    height: 28px;
    text-align: right;
  }
  .actions {
    text-align: right;
    width: 1%;
  }
  .actions button {
    opacity: 0;
  }
  tr:hover .actions button {
    opacity: 1;
  }
  .drawer {
    border-left: 1px solid var(--border);
    background: var(--surface);
    display: grid;
    grid-template-rows: auto 1fr auto;
    min-height: 0;
  }
  .drawer-head,
  .drawer-foot {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 14px 16px;
  }
  .drawer-head {
    border-bottom: 1px solid var(--border);
  }
  .drawer-foot {
    border-top: 1px solid var(--border);
  }
  .form {
    overflow: auto;
    padding: 16px;
    display: grid;
    gap: 12px;
    align-content: start;
  }
  .form h3 {
    margin-top: 6px;
  }
  label {
    display: grid;
    gap: 5px;
  }
  label span {
    font-size: 12px;
    color: var(--body);
  }
  label.check {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--body);
    cursor: pointer;
  }
  .two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  input[type="color"] {
    padding: 3px;
    width: 100%;
  }
</style>
