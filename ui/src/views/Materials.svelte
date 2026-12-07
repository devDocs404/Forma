<script lang="ts">
  import { api, type Material } from "../lib/api";
  import { costPerGram, getCurrency } from "../lib/format";

  let materials = $state<Material[]>([]);
  let editing = $state<Material | null>(null);

  const load = async () => (materials = await api.listMaterials());
  load();

  const blank = (): Material => ({
    id: 0,
    name: "",
    kind: "PLA",
    brand: "",
    color: "#cccccc",
    density: 1.24,
    spoolWeightG: 1000,
    spoolPrice: 20,
    remainingG: 1000,
    isDefault: false,
  });

  async function save() {
    if (!editing || !editing.name.trim()) return;
    await api.saveMaterial($state.snapshot(editing));
    editing = null;
    load();
  }

  async function remove(m: Material) {
    if (!confirm(`Delete material "${m.name}"? Projects and files using it fall back to no material.`)) return;
    await api.deleteMaterial(m.id);
    load();
  }

  async function makeDefault(m: Material) {
    await api.saveMaterial({ ...m, isDefault: true });
    load();
  }

  const kinds = ["PLA", "PLA+", "PETG", "ABS", "ASA", "TPU", "Nylon", "PC", "Other"];
</script>

<div class="page">
  <header>
    <h1>Materials</h1>
    <div class="grow"></div>
    <button class="primary" onclick={() => (editing = blank())}>New material</button>
  </header>

  <div class="card list">
    <table>
      <thead>
        <tr>
          <th>Name</th><th>Type</th><th>Brand</th><th class="num">Density</th><th class="num">Spool</th>
          <th class="num">Price</th><th class="num">Cost / g</th><th class="num">Remaining</th><th></th>
        </tr>
      </thead>
      <tbody>
        {#each materials as m (m.id)}
          <tr>
            <td><i class="swatch" style:background={m.color}></i>{m.name}
              {#if m.isDefault}<span class="badge">default</span>{/if}</td>
            <td>{m.kind}</td>
            <td>{m.brand}</td>
            <td class="num">{m.density.toFixed(2)} g/cm³</td>
            <td class="num">{m.spoolWeightG} g</td>
            <td class="num">{getCurrency()}{m.spoolPrice.toFixed(2)}</td>
            <td class="num">{getCurrency()}{costPerGram(m).toFixed(4)}</td>
            <td class="num">{m.remainingG} g</td>
            <td class="actions">
              {#if !m.isDefault}<button onclick={() => makeDefault(m)}>Make default</button>{/if}
              <button onclick={() => (editing = { ...m })}>Edit</button>
              <button class="danger" onclick={() => remove(m)}>Delete</button>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>

  {#if editing}
    <div class="card form">
      <h2>{editing.id ? "Edit material" : "New material"}</h2>
      <label>Name <input bind:value={editing.name} placeholder="e.g. eSun PLA+ Black" /></label>
      <label>Type <select bind:value={editing.kind}>{#each kinds as k}<option>{k}</option>{/each}</select></label>
      <label>Brand <input bind:value={editing.brand} /></label>
      <label>Colour <input type="color" bind:value={editing.color} /></label>
      <label>Density (g/cm³) <input type="number" step="0.01" min="0.5" bind:value={editing.density} /></label>
      <label>Spool weight (g) <input type="number" step="50" min="1" bind:value={editing.spoolWeightG} /></label>
      <label>Spool price <input type="number" step="0.5" min="0" bind:value={editing.spoolPrice} /></label>
      <label>Remaining (g) <input type="number" step="10" min="0" bind:value={editing.remainingG} /></label>
      <label>Default <input type="checkbox" bind:checked={editing.isDefault} /></label>
      <div class="buttons">
        <button onclick={() => (editing = null)}>Cancel</button>
        <button class="primary" onclick={save} disabled={!editing.name.trim()}>Save</button>
      </div>
    </div>
  {/if}
</div>

<style>
  .page {
    padding: 20px 24px;
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 14px;
    overflow: auto;
  }
  header {
    display: flex;
    align-items: center;
  }
  .grow {
    flex: 1;
  }
  .list {
    padding: 0;
    overflow: auto;
  }
  .actions {
    text-align: right;
  }
  .actions button {
    padding: 2px 8px;
    font-size: 12px;
  }
  .form {
    display: grid;
    gap: 8px;
    max-width: 460px;
  }
  .form label {
    display: grid;
    grid-template-columns: 160px 1fr;
    align-items: center;
    color: var(--muted);
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
