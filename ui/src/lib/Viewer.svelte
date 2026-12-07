<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "./api";
  import Icon from "./ui/Icon.svelte";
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
      })
      .catch((e) => token === loadToken && (error = String(e)))
      .finally(() => token === loadToken && (loading = false));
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
    </div>
  </div>

  {#if loading}<div class="overlay"><span class="spinner"></span></div>{/if}
  {#if error}<div class="overlay err">{error}</div>{/if}
  {#if fileId == null && !loading}<div class="overlay muted">No preview</div>{/if}
  <div class="hint faint">Drag to orbit · right-drag to pan · scroll to zoom</div>
</div>

<style>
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
