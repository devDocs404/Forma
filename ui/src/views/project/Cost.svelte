<script lang="ts">
  import { api, type ProjectSummary } from "../../lib/api";
  import { computeBom } from "../../lib/bom";
  import { grams, money, rate } from "../../lib/format";
  import { go, pandora, toast } from "../../lib/stores.svelte";
  import Icon from "../../lib/ui/Icon.svelte";

  let { summary, refresh }: { summary: ProjectSummary; refresh: () => Promise<void> } = $props();

  let units = $state(1);
  const t = $derived(summary.totals);
  const linked = $derived(pandora.snapshot?.projects.find((p) => p.id === summary.project.pandoraProjectId) ?? null);
  const bom = $derived(linked && pandora.snapshot ? computeBom(linked, pandora.snapshot, units) : null);

  const prints = $derived(t.supplierCost * units);
  const own = $derived(t.filamentCost * units);
  const electronics = $derived(bom?.cost ?? 0);
  const total = $derived(prints + electronics);

  // Calibration from files that have slicer weights.
  const ratio = $derived(t.slicerFiles && t.slicerEstimateG > 0 ? t.slicerWeightG / t.slicerEstimateG : null);

  async function applyCalibration() {
    if (!ratio) return;
    const s = { ...summary.project.settings, calibrationFactor: +(summary.project.settings.calibrationFactor * ratio).toFixed(4) };
    await api.setProjectSettings(summary.project.id, summary.project.materialId, s);
    toast(`Calibration set to ×${s.calibrationFactor}`, "ok");
    refresh();
  }

  const share = (v: number) => (total > 0 ? (v / total) * 100 : 0);
</script>

<div class="page fade-in">
  <div class="hero panel">
    <div class="total">
      <span class="label">Total build cost</span>
      <span class="amount mono">{money(total)}</span>
      <span class="faint">printed parts at supplier rates{bom ? " + electronics BOM" : ""}</span>
    </div>
    <div class="units">
      <span class="label">Units</span>
      <div class="stepper">
        <button class="icon sm" onclick={() => (units = Math.max(1, units - 1))} aria-label="Fewer units">−</button>
        <input type="number" min="1" bind:value={units} aria-label="Units" />
        <button class="icon sm" onclick={() => units++} aria-label="More units">+</button>
      </div>
    </div>
    {#if total > 0}
      <div class="split" aria-hidden="true">
        <span style:width="{share(prints)}%" class="c-prints"></span>
        <span style:width="{share(electronics)}%" class="c-elec"></span>
      </div>
    {/if}
  </div>

  <div class="tiles">
    <div class="panel tile">
      <div class="tile-head"><span class="sq c-prints"></span>Printed parts</div>
      <div class="stat"><span class="value">{money(prints)}</span><span class="sub">{grams(t.weightG * units)} · supplier rates</span></div>
      {#if t.unpricedFiles}<p class="warn-note"><Icon name="alert" size={13} /> {t.unpricedFiles} model{t.unpricedFiles > 1 ? "s" : ""} use a material with no supplier rate</p>{/if}
    </div>
    <div class="panel tile">
      <div class="tile-head"><span class="sq c-elec"></span>Electronics BOM</div>
      {#if bom}
        <div class="stat"><span class="value">{money(electronics)}</span><span class="sub">{linked?.name} · {bom.rows.length} lines</span></div>
        {#if bom.shortLines}<p class="warn-note"><Icon name="alert" size={13} /> {bom.shortLines} line{bom.shortLines > 1 ? "s" : ""} short for {units} unit{units > 1 ? "s" : ""}</p>{/if}
        {#if bom.unpriced}<p class="note">{bom.unpriced} lines have no ₹ price in Pandora</p>{/if}
      {:else}
        <div class="stat"><span class="value faint">—</span></div>
        <button class="sm" onclick={() => go({ view: "project", id: summary.project.id, tab: "bom" })}><Icon name="link" size={13} /> Link a BOM</button>
      {/if}
    </div>
    <div class="panel tile">
      <div class="tile-head"><span class="sq c-own"></span>If you print it yourself</div>
      <div class="stat"><span class="value">{money(own)}</span><span class="sub">filament at your spool prices · saves {money(Math.max(0, prints - own))}</span></div>
    </div>
  </div>

  <div class="panel">
    <div class="section-head"><h2>Printed parts by material</h2></div>
    <table>
      <thead>
        <tr><th>Material</th><th class="num">Models</th><th class="num">Weight</th><th class="num">Supplier rate</th><th class="num">Supplier</th><th class="num">Own spool</th></tr>
      </thead>
      <tbody>
        {#each summary.byMaterial as m}
          <tr>
            <td><div class="row"><span class="swatch" style:background={m.color || "#555"}></span>{m.name}</div></td>
            <td class="num">{m.files}</td>
            <td class="num">{grams(m.weightG * units)}</td>
            <td class="num">{m.supplierRate ? rate(m.supplierRate) : "—"}</td>
            <td class="num">{m.supplierRate ? money(m.supplierCost * units) : "—"}</td>
            <td class="num muted">{money(m.filamentCost * units)}</td>
          </tr>
        {:else}
          <tr><td colspan="6" class="faint">No analysed models yet.</td></tr>
        {/each}
      </tbody>
    </table>
  </div>

  <div class="panel calib">
    <div>
      <h2>Estimate accuracy</h2>
      {#if ratio}
        <p class="muted">
          Across {t.slicerFiles} model{t.slicerFiles > 1 ? "s" : ""} with slicer weights, your slicer reports
          <b>{grams(t.slicerWeightG)}</b> and Forma estimates <b>{grams(t.slicerEstimateG)}</b>
          ({((t.slicerEstimateG / t.slicerWeightG - 1) * 100).toFixed(1)}%).
        </p>
      {:else}
        <p class="muted">Type your slicer's weight next to a model on the Models tab. Forma uses it for the quote and shows how far off the estimate is.</p>
      {/if}
    </div>
    {#if ratio && Math.abs(ratio - 1) > 0.005}
      <button onclick={applyCalibration}>Calibrate estimates ×{ratio.toFixed(3)}</button>
    {/if}
  </div>
</div>

<style>
  .page {
    height: 100%;
    overflow: auto;
    padding: 20px;
    display: grid;
    gap: 14px;
    align-content: start;
    max-width: 1100px;
  }
  .hero {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 16px;
    padding: 20px;
    align-items: end;
  }
  .total {
    display: grid;
    gap: 2px;
  }
  .label {
    font-size: 12px;
    color: var(--body);
  }
  .amount {
    font-size: 38px;
    line-height: 46px;
    font-weight: 600;
    letter-spacing: -0.04em;
  }
  .units {
    display: grid;
    gap: 4px;
    justify-items: end;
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
  .split {
    grid-column: 1 / -1;
    display: flex;
    height: 6px;
    border-radius: 3px;
    overflow: hidden;
    gap: 2px;
    background: var(--surface-2);
  }
  .c-prints {
    background: #5aa9e6;
  }
  .c-elec {
    background: #8b7cf6;
  }
  .c-own {
    background: #4ade80;
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 12px;
  }
  .tile {
    padding: 16px;
    display: grid;
    gap: 10px;
    align-content: start;
  }
  .tile-head {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
    color: var(--body);
  }
  .sq {
    width: 8px;
    height: 8px;
    border-radius: 2px;
  }
  .tile button {
    justify-self: start;
  }
  .warn-note {
    display: flex;
    gap: 6px;
    align-items: center;
    margin: 0;
    font-size: 12px;
    color: var(--warn);
  }
  .section-head {
    padding: 14px 16px 10px;
  }
  .panel table th:first-child,
  .panel table td:first-child {
    padding-left: 16px;
  }
  .panel tbody tr:last-child td {
    border-bottom: none;
  }
  .calib {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 16px;
  }
  .calib > div {
    flex: 1;
  }
  .calib p {
    margin: 4px 0 0;
  }
  .calib b {
    color: var(--ink);
    font-weight: 500;
  }
</style>
