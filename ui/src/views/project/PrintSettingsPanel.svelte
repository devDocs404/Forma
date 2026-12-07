<script lang="ts">
  import { untrack } from "svelte";
  import { api, type Adhesion, type PrintSettings, type Project } from "../../lib/api";
  import { rate } from "../../lib/format";
  import { materials } from "../../lib/stores.svelte";
  import Icon from "../../lib/ui/Icon.svelte";

  let { project, refresh, onClose }: { project: Project; refresh: () => Promise<void>; onClose: () => void } = $props();

  // Local copy so typing is instant; saved debounced.
  let s = $state<PrintSettings>(untrack(() => ({ ...project.settings })));
  let materialId = $state<number | null>(untrack(() => project.materialId));
  let saved = $state(true);

  let timer: ReturnType<typeof setTimeout> | undefined;
  function changed() {
    saved = false;
    clearTimeout(timer);
    timer = setTimeout(async () => {
      await api.setProjectSettings(project.id, materialId, $state.snapshot(s));
      saved = true;
      refresh();
    }, 200);
  }

  const DEFAULTS: PrintSettings = {
    infillPercent: 20,
    wallCount: 2,
    nozzleDiameterMm: 0.4,
    layerHeightMm: 0.2,
    topLayers: 4,
    bottomLayers: 4,
    scale: 1,
    lineOverlapPercent: 3.5,
    adhesion: "brim",
    brimWidthMm: 8,
    firstLayerHeightMm: 0.3,
    calibrationFactor: 1,
    preferredWallMm: 1.6,
    minWallMm: 1.2,
  };

  function reset() {
    s = { ...DEFAULTS };
    changed();
  }

  const setAdhesion = (a: Adhesion) => {
    s.adhesion = a;
    changed();
  };
  const presets = [10, 15, 20, 40, 100];
</script>

<aside class="panel-drawer fade-in" aria-label="Print settings">
  <div class="head">
    <h2>Print settings</h2>
    <span class="saved" class:dim={!saved}>{saved ? "Saved" : "Saving…"}</span>
    <button class="sm icon ghost" onclick={onClose} aria-label="Close"><Icon name="x" /></button>
  </div>

  <div class="form">
    <label>
      <span>Default material</span>
      <select bind:value={materialId} onchange={changed}>
        <option value={null}>None</option>
        {#each materials.list as m}
          <option value={m.id}>{m.name} · {m.supplierRate ? rate(m.supplierRate) : "no supplier rate"}</option>
        {/each}
      </select>
    </label>

    <div class="field">
      <span>Infill <b class="mono">{s.infillPercent}%</b></span>
      <input type="range" min="0" max="100" step="1" bind:value={s.infillPercent} oninput={changed} />
      <div class="chips">
        {#each presets as p}
          <button class="sm" class:on={s.infillPercent === p} onclick={() => ((s.infillPercent = p), changed())}>{p}%</button>
        {/each}
      </div>
    </div>

    <div class="grid2">
      <label><span>Walls</span><input type="number" min="0" step="1" bind:value={s.wallCount} oninput={changed} /></label>
      <label><span>Line width (mm)</span><input type="number" min="0.1" step="0.05" bind:value={s.nozzleDiameterMm} oninput={changed} /></label>
      <label><span>Layer height (mm)</span><input type="number" min="0.04" step="0.02" bind:value={s.layerHeightMm} oninput={changed} /></label>
      <label><span>Scale</span><input type="number" min="0.01" step="0.05" bind:value={s.scale} oninput={changed} /></label>
      <label><span>Top layers</span><input type="number" min="0" step="1" bind:value={s.topLayers} oninput={changed} /></label>
      <label><span>Bottom layers</span><input type="number" min="0" step="1" bind:value={s.bottomLayers} oninput={changed} /></label>
    </div>

    <div class="field">
      <span>Bed adhesion</span>
      <div class="seg">
        {#each ["none", "skirt", "brim"] as const as a}
          <button class:on={s.adhesion === a} onclick={() => setAdhesion(a)}>{a[0].toUpperCase() + a.slice(1)}</button>
        {/each}
      </div>
    </div>
    <div class="grid2">
      {#if s.adhesion === "brim"}
        <label><span>Brim width (mm)</span><input type="number" min="0" step="1" bind:value={s.brimWidthMm} oninput={changed} /></label>
      {/if}
      <label><span>First layer (mm)</span><input type="number" min="0.05" step="0.05" bind:value={s.firstLayerHeightMm} oninput={changed} /></label>
    </div>

    <h3>Wall thickness rule</h3>
    <div class="grid2">
      <label><span>Aim for at least (mm)</span><input type="number" min="0" step="0.1" bind:value={s.preferredWallMm} oninput={changed} /></label>
      <label><span>Never below (mm)</span><input type="number" min="0" step="0.1" bind:value={s.minWallMm} oninput={changed} /></label>
    </div>
    <p class="note">
      Models are flagged when more than 1% of their surface sits on a thinner wall. 1.6 mm = 4 lines of 0.4 mm,
      1.2 mm = 3 lines.
    </p>

    <h3>Tuning</h3>
    <div class="grid2">
      <label><span>Line overlap %</span><input type="number" min="0" step="0.5" bind:value={s.lineOverlapPercent} oninput={changed} /></label>
      <label><span>Calibration ×</span><input type="number" min="0" step="0.01" bind:value={s.calibrationFactor} oninput={changed} /></label>
    </div>
    <p class="note">
      Defaults follow Cura (20% infill, 2 walls, 4 top/bottom, 8 mm brim). Estimates update instantly from cached
      geometry. Enter slicer weights on the Models tab to calibrate.
    </p>
    <button class="ghost sm reset" onclick={reset}><Icon name="refresh" size={13} /> Reset to defaults</button>
  </div>
</aside>

<style>
  .panel-drawer {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    width: 330px;
    z-index: 20;
    background: var(--surface);
    border-left: 1px solid var(--border);
    box-shadow: -16px 0 40px rgb(0 0 0 / 0.35);
    display: grid;
    grid-template-rows: auto 1fr;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--border);
  }
  .head h2 {
    flex: 1;
  }
  .saved {
    font-size: 12px;
    color: var(--ok);
  }
  .saved.dim {
    color: var(--faint);
  }
  .form {
    overflow: auto;
    padding: 16px;
    display: grid;
    gap: 14px;
    align-content: start;
  }
  label,
  .field {
    display: grid;
    gap: 6px;
  }
  label > span,
  .field > span {
    font-size: 12px;
    color: var(--body);
  }
  .field b {
    color: var(--ink);
    font-weight: 500;
    margin-left: 4px;
  }
  .grid2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  input[type="range"] {
    height: auto;
    padding: 0;
    border: none;
    accent-color: var(--ink);
  }
  input[type="range"]:focus {
    box-shadow: none;
  }
  .chips {
    display: flex;
    gap: 4px;
  }
  .chips button {
    flex: 1;
    font-family: var(--mono);
    font-size: 11.5px;
    padding: 0;
  }
  .chips button.on {
    background: var(--ink);
    color: var(--bg);
    border-color: var(--ink);
  }
  .seg {
    width: 100%;
  }
  .seg button {
    flex: 1;
  }
  .reset {
    justify-self: start;
  }
</style>
