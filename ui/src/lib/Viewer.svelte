<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "./api";
  import Icon from "./ui/Icon.svelte";
  import { ModelViewer, type ViewName } from "./viewer";
  import { viewerPrefs } from "./stores.svelte";

  type Walls = { minMm: number; preferredMm: number; scale: number };
  let { fileId, color, walls }: { fileId: number | null; color?: string; walls?: Walls } = $props();
  let wallsBusy = $state(false);
  const thickCache = new Map<number, Float32Array>();

  let host: HTMLDivElement;
  let viewer = $state.raw<ModelViewer | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let wireframe = $state(false);
  let ortho = $state(false);
  let grid = $state(true);
  let bbox = $state(false);
  let loadToken = 0;

  // Meshes already fetched this session: switching back is instant.
  const cache = new Map<number, Float32Array>();
  const MAX_CACHED = 12;

  onMount(() => {
    viewer = new ModelViewer(host);
    return () => viewer?.dispose();
  });

  async function fetchMesh(id: number) {
    const hit = cache.get(id);
    if (hit) return hit;
    const m = await api.getMesh(id);
    cache.set(id, m);
    if (cache.size > MAX_CACHED) cache.delete(cache.keys().next().value!);
    return m;
  }

  $effect(() => {
    const id = fileId;
    const c = color;
    if (!viewer) return;
    const token = ++loadToken;
    error = null;
    if (id == null) {
      viewer.clear();
      return;
    }
    loading = !cache.has(id);
    fetchMesh(id)
      .then((positions) => {
        if (token !== loadToken || !viewer) return; // a newer selection won
        viewer.clear();
        viewer.setModel(id, positions, c);
        viewer.setWireframe(wireframe);
        viewer.setBoundingBox(bbox);
        shownId = id;
      })
      .catch((e) => token === loadToken && (error = String(e)))
      .finally(() => token === loadToken && (loading = false));
  });

  // Thin-wall colouring: fetched per model on first use, then cached for the session.
  let shownId = $state<number | null>(null);
  $effect(() => {
    const id = shownId;
    const on = viewerPrefs.walls;
    const w = walls;
    if (!viewer || id == null || id !== fileId) return;
    if (!on || !w) {
      viewer.setThickness(id, null);
      return;
    }
    const hit = thickCache.get(id);
    if (hit) {
      viewer.setThickness(id, hit, w.minMm, w.preferredMm, w.scale);
      return;
    }
    wallsBusy = true;
    api
      .getThicknessMap(id)
      .then((map) => {
        thickCache.set(id, map);
        if (viewerPrefs.walls && shownId === id) viewer?.setThickness(id, map, w.minMm, w.preferredMm, w.scale);
      })
      .catch((e) => (error = String(e)))
      .finally(() => (wallsBusy = false));
  });

  $effect(() => viewer?.setWireframe(wireframe));
  $effect(() => viewer?.setOrthographic(ortho));
  $effect(() => viewer?.setGrid(grid));
  $effect(() => viewer?.setBoundingBox(bbox));

  const views: [ViewName, string][] = [
    ["iso", "3D"],
    ["front", "F"],
    ["back", "B"],
    ["left", "L"],
    ["right", "R"],
    ["top", "T"],
    ["bottom", "Bt"],
  ];
</script>

<div class="viewer">
  <div class="canvas" bind:this={host}></div>

  <div class="bar top">
    <div class="group">
      {#each views as [v, label]}
        <button onclick={() => viewer?.setView(v)} title="{v} view">{label}</button>
      {/each}
    </div>
    <div class="group">
      <button onclick={() => viewer?.fit()} title="Fit to screen"><Icon name="fit" size={13} /></button>
      <button class:on={ortho} onclick={() => (ortho = !ortho)} title="Orthographic">Ortho</button>
      <button class:on={wireframe} onclick={() => (wireframe = !wireframe)} title="Wireframe"><Icon name="wire" size={13} /></button>
      <button class:on={grid} onclick={() => (grid = !grid)} title="Grid & axes"><Icon name="grid" size={13} /></button>
      <button class:on={bbox} onclick={() => (bbox = !bbox)} title="Bounding box"><Icon name="box" size={13} /></button>
      {#if walls}
        <button class:on={viewerPrefs.walls} onclick={() => (viewerPrefs.walls = !viewerPrefs.walls)} title="Colour thin walls">Walls</button>
      {/if}
    </div>
  </div>

  {#if walls && viewerPrefs.walls}
    <div class="legend">
      {#if wallsBusy}<span class="spinner sm"></span> Measuring…
      {:else}
        <span><i style:background="#f04545"></i>under {walls.minMm} mm</span>
        <span><i style:background="#f59e1a"></i>under {walls.preferredMm} mm</span>
        <span><i style:background="#9ea3a8"></i>OK</span>
      {/if}
    </div>
  {/if}

  {#if loading}<div class="overlay"><span class="spinner"></span></div>{/if}
  {#if error}<div class="overlay err">{error}</div>{/if}
  {#if fileId == null && !loading}<div class="overlay muted">No preview</div>{/if}
  <div class="hint faint">Drag to orbit · right-drag to pan · scroll to zoom</div>
</div>

<style>
  .legend {
    position: absolute;
    left: 8px;
    bottom: 8px;
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 4px 8px;
    border-radius: 7px;
    font-size: 11.5px;
    color: var(--body);
    background: rgb(17 17 17 / 0.85);
    border: 1px solid var(--border);
  }
  .legend span {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .legend i {
    width: 9px;
    height: 9px;
    border-radius: 2px;
  }
  .viewer {
    position: relative;
    height: 100%;
    overflow: hidden;
    background: #0d0d0d;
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
  .bar {
    position: absolute;
    left: 8px;
    right: 8px;
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    justify-content: space-between;
    pointer-events: none;
  }
  .top {
    top: 8px;
  }
  .group {
    display: flex;
    gap: 1px;
    padding: 2px;
    border-radius: 7px;
    background: rgb(17 17 17 / 0.85);
    border: 1px solid var(--border);
    backdrop-filter: blur(6px);
    pointer-events: auto;
  }
  .group button {
    height: 24px;
    min-width: 26px;
    padding: 0 6px;
    border: none;
    background: transparent;
    color: var(--body);
    font-size: 11px;
    font-family: var(--mono);
    border-radius: 5px;
  }
  .group button:hover {
    color: var(--ink);
    background: var(--surface-3);
  }
  .group button.on {
    color: var(--ink);
    background: var(--surface-3);
    box-shadow: inset 0 0 0 1px var(--border-strong);
  }
  .overlay {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    pointer-events: none;
  }
  .err {
    color: var(--danger);
    padding: 1rem;
    text-align: center;
  }
  .spinner {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 2px solid var(--border-strong);
    border-top-color: var(--ink);
    animation: spin 0.7s linear infinite;
  }
  .spinner.sm {
    width: 11px;
    height: 11px;
    border-width: 1.5px;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .hint {
    position: absolute;
    left: 10px;
    bottom: 8px;
    font-size: 11px;
    pointer-events: none;
    opacity: 0;
    transition: opacity 0.2s;
  }
  .viewer:hover .hint {
    opacity: 1;
  }
</style>
