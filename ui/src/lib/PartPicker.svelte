<!-- Searchable inventory picker. Enter picks the highlighted part; when nothing
     fits, Enter keeps the typed text as a free-text (unmatched) line. -->
<script lang="ts">
  import type { Part } from "./api";
  import { searchParts } from "./match";
  import { pandora } from "./stores.svelte";
  import Icon from "./ui/Icon.svelte";

  let {
    onpick,
    placeholder = "Search parts: name, value, package, LCSC…",
    allowText = true,
    autofocus = false,
    initial = "",
    candidates = null,
    compact = false,
  }: {
    onpick: (part: Part | null, text: string) => void;
    placeholder?: string;
    allowText?: boolean;
    autofocus?: boolean;
    initial?: string;
    /** Shown first when the query is empty (e.g. ambiguous import matches). */
    candidates?: Part[] | null;
    compact?: boolean;
  } = $props();

  // svelte-ignore state_referenced_locally
  let query = $state(initial);
  let open = $state(false);
  let active = $state(0);
  let input: HTMLInputElement | undefined = $state();

  const results = $derived.by(() => {
    const parts = pandora.snapshot?.parts ?? [];
    if (!query.trim() && candidates?.length) return candidates;
    return searchParts(parts, query, 40);
  });
  const textOption = $derived(allowText && query.trim().length > 0);
  const total = $derived(results.length + (textOption ? 1 : 0));

  $effect(() => {
    query;
    active = 0;
  });
  // Focus without popping the list open; it opens on typing or a click.
  let quietFocus = false;
  $effect(() => {
    if (autofocus && input) {
      quietFocus = true;
      input.focus();
      quietFocus = false;
    }
  });

  function pick(i: number) {
    if (i < results.length) onpick(results[i], query.trim());
    else if (textOption) onpick(null, query.trim());
    else return;
    query = "";
    open = false;
  }

  function key(e: KeyboardEvent) {
    if (e.key === "ArrowDown") {
      open = true;
      active = Math.min(total - 1, active + 1);
      e.preventDefault();
    } else if (e.key === "ArrowUp") {
      active = Math.max(0, active - 1);
      e.preventDefault();
    } else if (e.key === "Enter" && open && total) {
      pick(active);
      e.preventDefault();
    } else if (e.key === "Escape" && open) {
      open = false;
      e.stopPropagation();
    }
  }

  function scrollIntoView(node: HTMLElement, on: boolean) {
    const run = (v: boolean) => v && node.scrollIntoView({ block: "nearest" });
    run(on);
    return { update: run };
  }
</script>

<div class="picker" class:compact>
  <div class="search">
    <Icon name="search" size={14} />
    <input
      bind:this={input}
      bind:value={query}
      {placeholder}
      onfocus={() => !quietFocus && (open = true)}
      onclick={() => (open = true)}
      oninput={() => (open = true)}
      onblur={() => setTimeout(() => (open = false), 120)}
      onkeydown={key}
      aria-label="Find a part"
      autocomplete="off"
      spellcheck="false"
    />
  </div>
  {#if open && total}
    <div class="menu" role="listbox">
      {#each results as p, i (p.id)}
        <button
          class="opt"
          class:on={i === active}
          role="option"
          aria-selected={i === active}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => pick(i)}
          onmouseenter={() => (active = i)}
          use:scrollIntoView={i === active}
        >
          <span class="main">
            <span class="truncate name">{p.name}</span>
            <span class="faint truncate">{[p.value, p.package, p.category].filter(Boolean).join(" · ")}</span>
          </span>
          {#if p.location}<span class="loc faint truncate"><Icon name="pin" size={11} />{p.location}</span>{/if}
          <span class="stock mono" class:none={p.available <= 0} class:low={p.lowStock && p.available > 0}>{p.available}</span>
        </button>
      {/each}
      {#if textOption}
        <button
          class="opt text"
          class:on={active === results.length}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => pick(results.length)}
          onmouseenter={() => (active = results.length)}
          use:scrollIntoView={active === results.length}
        >
          <Icon name="plus" size={13} />
          <span class="truncate">Add “{query.trim()}” as a part you don't stock</span>
        </button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .picker {
    position: relative;
    min-width: 0;
  }
  .compact .search {
    height: 28px;
  }
  .menu {
    position: absolute;
    z-index: 40;
    top: calc(100% + 4px);
    left: 0;
    right: 0;
    min-width: 340px;
    max-height: 320px;
    overflow: auto;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 4px;
    box-shadow: 0 12px 32px rgb(0 0 0 / 0.45);
    animation: pop 0.12s ease-out;
  }
  @keyframes pop {
    from {
      opacity: 0;
      transform: translateY(-3px);
    }
  }
  .opt {
    width: 100%;
    height: auto;
    min-height: 40px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 5px 8px;
    border: none;
    border-radius: 6px;
    background: transparent;
    font-weight: 400;
    text-align: left;
  }
  .opt.on {
    background: var(--surface-2);
  }
  .main {
    flex: 1;
    min-width: 0;
    display: grid;
    line-height: 16px;
  }
  .main .faint {
    font-size: 11.5px;
  }
  .name {
    color: var(--ink);
  }
  .loc {
    display: flex;
    align-items: center;
    gap: 3px;
    font-size: 11.5px;
    max-width: 110px;
  }
  .stock {
    min-width: 32px;
    text-align: right;
    font-size: 12px;
    color: var(--ok);
  }
  .stock.low {
    color: var(--warn);
  }
  .stock.none {
    color: var(--danger);
  }
  .text {
    color: var(--body);
    min-height: 34px;
  }
</style>
