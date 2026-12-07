<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "./api";
  import { ModelViewer, type ViewName } from "./viewer";

  let { fileId, color }: { fileId: number | null; color?: string } = $props();

  let host: HTMLDivElement;
  let viewer = $state.raw<ModelViewer | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let wireframe = $state(false);
  let ortho = $state(false);
  let grid = $state(true);
  let bbox = $state(false);
  let loadToken = 0;

  onMount(() => {
    viewer = new ModelViewer(host);
    return () => viewer?.dispose();
  });

  $effect(() => {
    const id = fileId;
    const c = color;
    if (!viewer) return;
    const token = ++loadToken;
    viewer.clear();
    error = null;
    if (id == null) return;
    loading = true;
    api
      .getMesh(id)
      .then((positions) => {
        if (token !== loadToken || !viewer) return; // a newer selection won
        viewer.setModel(id, positions, c);
        viewer.setWireframe(wireframe);
        viewer.setBoundingBox(bbox);
      })
      .catch((e) => token === loadToken && (error = String(e)))
      .finally(() => token === loadToken && (loading = false));
  });

  $effect(() => viewer?.setWireframe(wireframe));
  $effect(() => viewer?.setOrthographic(ortho));
  $effect(() => viewer?.setGrid(grid));
  $effect(() => viewer?.setBoundingBox(bbox));

  const views: ViewName[] = ["iso", "front", "back", "left", "right", "top", "bottom"];
</script>

<div class="viewer">
  <div class="canvas" bind:this={host}></div>
  <div class="toolbar">
    {#each views as v}
      <button onclick={() => viewer?.setView(v)}>{v}</button>
    {/each}
    <span class="sep"></span>
    <button onclick={() => viewer?.fit()} title="Fit to screen">fit</button>
    <label><input type="checkbox" bind:checked={ortho} /> ortho</label>
    <label><input type="checkbox" bind:checked={wireframe} /> wire</label>
    <label><input type="checkbox" bind:checked={grid} /> grid</label>
    <label><input type="checkbox" bind:checked={bbox} /> bbox</label>
  </div>
  {#if loading}<div class="overlay">Loading…</div>{/if}
  {#if error}<div class="overlay err">{error}</div>{/if}
  {#if fileId == null}<div class="overlay muted">Select a file to preview</div>{/if}
</div>

<style>
  .viewer {
    position: relative;
    height: 100%;
    min-height: 240px;
    border-radius: 8px;
    overflow: hidden;
    background: #1c1f24;
  }
  .canvas {
    position: absolute;
    inset: 0;
  }
  .canvas :global(canvas) {
    display: block;
    width: 100%;
    height: 100%;
  }
  .toolbar {
    position: absolute;
    left: 6px;
    right: 6px;
    bottom: 6px;
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    align-items: center;
    font-size: 11px;
  }
  .toolbar button {
    padding: 2px 6px;
    font-size: 11px;
  }
  .toolbar label {
    display: flex;
    align-items: center;
    gap: 2px;
    color: var(--muted);
  }
  .sep {
    width: 6px;
  }
  .overlay {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    pointer-events: none;
    color: var(--text);
  }
  .muted {
    color: var(--muted);
  }
  .err {
    color: var(--danger);
    padding: 1rem;
    text-align: center;
  }
</style>
