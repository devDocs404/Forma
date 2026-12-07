<!-- Asks which model a slicer file belongs to when its name and objects match none. -->
<script lang="ts">
  import type { FileSummary, SlicerImport } from "./api";
  import { duration, grams } from "./format";
  import { assignSlicerFile, reportGrams } from "./slicer";
  import Icon from "./ui/Icon.svelte";

  let { items, files, onclose }: { items: SlicerImport[]; files: FileSummary[]; onclose: (changed: boolean) => void } =
    $props();

  // svelte-ignore state_referenced_locally
  let picks = $state<Record<string, number | "">>(Object.fromEntries(items.map((i) => [i.path, ""])));
  let saving = $state(false);
  const chosen = $derived(Object.values(picks).filter((v) => v !== "").length);

  async function apply() {
    saving = true;
    for (const imp of items) {
      const f = files.find((x) => x.id === picks[imp.path]);
      if (f) await assignSlicerFile(imp, f);
    }
    saving = false;
    onclose(true);
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose(false)} />

<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose(false)}>
  <div class="dialog" role="dialog" aria-modal="true" aria-label="Match slicer files">
    <div>
      <h2>Which model is this?</h2>
      <p class="muted">These slicer files don't name a model in this project. Pick one for each, or skip it.</p>
    </div>
    <div class="list">
      {#each items as imp (imp.path)}
        {@const r = imp.report!}
        <div class="item">
          <div class="file">
            <Icon name="file" size={15} />
            <div class="two">
              <span class="truncate" title={imp.path}>{imp.name}</span>
              <span class="faint">
                {r.slicer}
                {#if r.grams != null}· {grams(r.grams)}{:else if r.lengthMm != null}· {(r.lengthMm / 1000).toFixed(2)} m{/if}
                {#if r.timeS}· {duration(r.timeS)}{/if}
              </span>
            </div>
          </div>
          <select bind:value={picks[imp.path]} aria-label="Model for {imp.name}">
            <option value="">Skip</option>
            {#each files as f (f.id)}
              {@const g = reportGrams(r, f)}
              <option value={f.id}>{f.name}{f.weightG && g ? ` (est. ${grams(f.weightG)})` : ""}</option>
            {/each}
          </select>
        </div>
      {/each}
    </div>
    <div class="row actions">
      <button onclick={() => onclose(false)}>Cancel</button>
      <button class="primary" disabled={!chosen || saving} onclick={apply}>Save to {chosen || "…"} model{chosen === 1 ? "" : "s"}</button>
    </div>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: rgb(0 0 0 / 0.55);
    display: grid;
    place-items: center;
  }
  .dialog {
    width: min(620px, 92vw);
    max-height: 80vh;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 20px;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
    gap: 14px;
    box-shadow: 0 16px 48px rgb(0 0 0 / 0.5);
  }
  p {
    margin: 4px 0 0;
  }
  .list {
    overflow: auto;
    display: grid;
    gap: 8px;
  }
  .item {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 240px;
    gap: 12px;
    align-items: center;
    padding: 10px;
    border: 1px solid var(--border);
    border-radius: 8px;
  }
  .file {
    display: flex;
    gap: 10px;
    align-items: center;
    min-width: 0;
  }
  .two {
    display: grid;
    min-width: 0;
    line-height: 17px;
  }
  .two .faint {
    font-size: 12px;
  }
  .actions {
    justify-content: flex-end;
    gap: 8px;
  }
</style>
