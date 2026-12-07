<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import type { Part } from "../../lib/api";
  import { int, matches, money } from "../../lib/format";
  import { go, pandora } from "../../lib/stores.svelte";
  import Icon from "../../lib/ui/Icon.svelte";
  import Connect from "./Connect.svelte";

  let { filter, partId }: { filter?: "low"; partId?: number } = $props();

  let query = $state("");
  let category = $state<string | null>(null);
  type SortKey = "name" | "category" | "available" | "price";
  let sortKey = $state<SortKey>("category");
  let sortAsc = $state(true);
  let searchEl = $state<HTMLInputElement>();
  let tableEl = $state<HTMLDivElement>();

  const parts = $derived(pandora.snapshot?.parts ?? []);
  const scoped = $derived(filter === "low" ? parts.filter((p) => p.lowStock || p.available < 0) : parts);
  const categories = $derived.by(() => {
    const m = new Map<string, number>();
    for (const p of scoped) m.set(p.category, (m.get(p.category) ?? 0) + 1);
    return [...m.entries()].sort((a, b) => a[0].localeCompare(b[0]));
  });

  const key = (p: Part, k: SortKey): string | number =>
    k === "name" ? p.name.toLowerCase() : k === "category" ? `${p.category} ${p.name}`.toLowerCase() : k === "available" ? p.available : (p.unitPriceInr ?? -1);

  const rows = $derived.by(() => {
    const list = scoped.filter(
      (p) =>
        (!category || p.category === category) &&
        matches(`${p.name} ${p.value ?? ""} ${p.package ?? ""} ${p.location ?? ""} ${p.specs ?? ""} ${p.category}`, query),
    );
    const dir = sortAsc ? 1 : -1;
    return list.sort((a, b) => {
      const va = key(a, sortKey),
        vb = key(b, sortKey);
      return va < vb ? -dir : va > vb ? dir : 0;
    });
  });

  const selected = $derived(parts.find((p) => p.id === partId) ?? null);
  const usedIn = $derived(
    selected
      ? (pandora.snapshot?.projects ?? [])
          .map((pr) => ({ pr, qty: pr.lines.filter((l) => l.partId === selected.id).reduce((s, l) => s + l.requiredQty, 0) }))
          .filter((x) => x.qty > 0)
      : [],
  );
  const stockValue = $derived(scoped.reduce((s, p) => s + (p.unitPriceInr ?? 0) * p.quantity, 0));

  function sortBy(k: SortKey) {
    if (sortKey === k) sortAsc = !sortAsc;
    else {
      sortKey = k;
      sortAsc = k !== "available";
    }
  }

  const open = (id: number | undefined, replace = false) => go({ view: "parts", filter, partId: id }, { replace });

  function onKey(e: KeyboardEvent) {
    const inField = (e.target as HTMLElement).closest("input, textarea, select");
    if (e.ctrlKey && e.key.toLowerCase() === "f") {
      e.preventDefault();
      searchEl?.focus();
      return;
    }
    if (inField) return;
    const i = rows.findIndex((r) => r.id === partId);
    if ((e.key === "ArrowDown" || e.key === "ArrowUp") && rows.length) {
      e.preventDefault();
      const next = rows[Math.max(0, Math.min(rows.length - 1, i + (e.key === "ArrowDown" ? 1 : -1)))];
      open(next.id, true);
      queueMicrotask(() => tableEl?.querySelector(`[data-id="${next.id}"]`)?.scrollIntoView({ block: "nearest" }));
    } else if (e.key === "Escape") open(undefined);
  }

  const stockClass = (p: Part) => (p.available < 0 || p.quantity === 0 ? "danger" : p.lowStock ? "warn" : "ok");
</script>

<svelte:window onkeydown={onKey} />

{#if !pandora.snapshot}
  <Connect />
{:else}
  <div class="layout" class:with-detail={selected}>
    <aside class="cats">
      <button class="cat" class:on={!category} onclick={() => (category = null)}>
        <span>All {filter === "low" ? "low stock" : "parts"}</span><span class="n mono">{scoped.length}</span>
      </button>
      {#each categories as [c, n]}
        <button class="cat" class:on={category === c} onclick={() => (category = category === c ? null : c)}>
          <span class="truncate">{c}</span><span class="n mono">{n}</span>
        </button>
      {/each}
    </aside>

    <section class="list">
      <div class="tools">
        <div class="search">
          <Icon name="search" size={14} />
          <input bind:this={searchEl} bind:value={query} placeholder="Search name, value, package, location…" />
        </div>
        <div class="grow"></div>
        <span class="faint small">{rows.length} shown · stock value <span class="mono">{money(stockValue)}</span></span>
      </div>
      <div class="table" bind:this={tableEl}>
        <table>
          <thead>
            <tr>
              <th class="sortable" class:sorted={sortKey === "name"} onclick={() => sortBy("name")}>Part</th>
              <th class="sortable" class:sorted={sortKey === "category"} onclick={() => sortBy("category")}>Category</th>
              <th>Location</th>
              <th class="num">Qty</th>
              <th class="num">Reserved</th>
              <th class="num sortable" class:sorted={sortKey === "available"} onclick={() => sortBy("available")}>Available</th>
              <th class="num sortable" class:sorted={sortKey === "price"} onclick={() => sortBy("price")}>Unit ₹</th>
            </tr>
          </thead>
          <tbody>
            {#each rows as p (p.id)}
              <tr data-id={p.id} class="clickable" class:selected={p.id === partId} onclick={() => open(p.id)}>
                <td>
                  <div class="part">
                    <span class="truncate pname">{p.name}</span>
                    <span class="faint truncate">{[p.value, p.package].filter(Boolean).join(" · ") || "—"}</span>
                  </div>
                </td>
                <td class="muted">{p.category}</td>
                <td class="muted truncate loc">{p.location ?? ""}</td>
                <td class="num">{int(p.quantity)}</td>
                <td class="num faint">{p.reserved || ""}</td>
                <td class="num"><span class="badge {stockClass(p)} mono">{int(p.available)}</span></td>
                <td class="num">{p.unitPriceInr != null ? money(p.unitPriceInr) : ""}</td>
              </tr>
            {:else}
              <tr><td colspan="7" class="faint center">{filter === "low" ? "Nothing is low on stock." : "No parts match."}</td></tr>
            {/each}
          </tbody>
        </table>
      </div>
    </section>

    {#if selected}
      <aside class="detail fade-in">
        <div class="d-head">
          <div class="grow">
            <span class="faint small">{selected.category}</span>
            <h2>{selected.name}</h2>
            <span class="muted">{[selected.value, selected.package].filter(Boolean).join(" · ")}</span>
          </div>
          <button class="sm icon ghost" onclick={() => open(undefined)} aria-label="Close"><Icon name="x" /></button>
        </div>

        <div class="stock">
          <div class="stat"><span class="label">On hand</span><span class="value">{int(selected.quantity)}</span></div>
          <div class="stat"><span class="label">Reserved</span><span class="value faint">{int(selected.reserved)}</span></div>
          <div class="stat"><span class="label">Available</span><span class="value" class:bad={stockClass(selected) !== "ok"}>{int(selected.available)}</span></div>
        </div>
        {#if selected.minStock}
          <div class="meter" title="Minimum stock {selected.minStock}">
            <span class={stockClass(selected)} style:width="{Math.min(100, (selected.quantity / (selected.minStock * 2)) * 100)}%"></span>
            <i style:left="50%"></i>
          </div>
          <span class="faint small">Minimum {selected.minStock}</span>
        {/if}

        <div class="kv">
          {#if selected.location}<span>Location</span><span>{selected.location}</span>{/if}
          <span>Best ₹ price</span><span>{selected.unitPriceInr != null ? money(selected.unitPriceInr) : "—"}</span>
          {#if selected.unitPriceInr != null}<span>Stock value</span><span>{money(selected.unitPriceInr * selected.quantity)}</span>{/if}
        </div>

        {#if selected.specs}
          <div><h3>Specs</h3><p class="specs">{selected.specs}</p></div>
        {/if}
        {#if selected.notes}
          <div><h3>Notes</h3><p class="specs">{selected.notes}</p></div>
        {/if}

        {#if selected.suppliers.length}
          <div>
            <h3>Suppliers</h3>
            <div class="suppliers">
              {#each selected.suppliers as s}
                <div class="supplier">
                  <div class="grow">
                    <div>{s.supplier}</div>
                    {#if s.partNumber}<div class="faint mono small">{s.partNumber}</div>{/if}
                  </div>
                  <span class="mono">{s.unitPrice != null ? `${s.currency && s.currency.toUpperCase() !== "INR" ? s.currency + " " + s.unitPrice : money(s.unitPrice)}` : ""}</span>
                  {#if s.url}
                    <button class="sm icon ghost" title="Open supplier page" onclick={() => openUrl(s.url!)}><Icon name="external" size={14} /></button>
                  {/if}
                </div>
              {/each}
            </div>
          </div>
        {/if}

        {#if usedIn.length}
          <div>
            <h3>Used in</h3>
            <div class="suppliers">
              {#each usedIn as u}
                <button class="supplier link-row" onclick={() => go({ view: "boms", id: u.pr.id })}>
                  <span class="grow left">{u.pr.name}</span>
                  <span class="badge">{u.pr.status}</span>
                  <span class="mono">×{u.qty}</span>
                </button>
              {/each}
            </div>
          </div>
        {/if}
      </aside>
    {/if}
  </div>
{/if}

<style>
  .layout {
    height: 100%;
    display: grid;
    grid-template-columns: 200px minmax(0, 1fr);
    min-height: 0;
  }
  .layout.with-detail {
    grid-template-columns: 200px minmax(0, 1fr) 360px;
  }
  .cats {
    border-right: 1px solid var(--border);
    overflow: auto;
    padding: 10px 8px;
    display: grid;
    align-content: start;
    gap: 1px;
  }
  .cat {
    justify-content: space-between;
    height: 30px;
    border: none;
    background: transparent;
    color: var(--body);
    font-weight: 400;
    padding: 0 10px;
  }
  .cat:hover {
    color: var(--ink);
  }
  .cat.on {
    background: var(--surface-2);
    color: var(--ink);
  }
  .n {
    font-size: 11px;
    color: var(--faint);
  }
  .list {
    display: grid;
    grid-template-rows: auto 1fr;
    min-width: 0;
    min-height: 0;
  }
  .tools {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
  }
  .search {
    width: 340px;
  }
  .small {
    font-size: 12px;
  }
  .table {
    overflow: auto;
    border-top: 1px solid var(--border);
  }
  .part {
    display: grid;
    line-height: 17px;
    max-width: 320px;
  }
  .pname {
    font-weight: 500;
  }
  .part .faint {
    font-size: 12px;
  }
  td {
    height: 46px;
  }
  .loc {
    max-width: 140px;
  }
  .center {
    text-align: center;
  }
  .detail {
    border-left: 1px solid var(--border);
    overflow: auto;
    padding: 16px;
    display: grid;
    gap: 16px;
    align-content: start;
    background: var(--surface);
  }
  .d-head {
    display: flex;
    gap: 8px;
    align-items: flex-start;
  }
  .d-head h2 {
    font-size: 17px;
    margin: 2px 0;
  }
  .stock {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
  }
  .value.bad {
    color: var(--warn);
  }
  .meter {
    position: relative;
    height: 6px;
    border-radius: 3px;
    background: var(--surface-3);
    margin-bottom: -10px;
  }
  .meter span {
    display: block;
    height: 100%;
    border-radius: 3px;
  }
  .meter span.ok {
    background: var(--ok);
  }
  .meter span.warn {
    background: var(--warn);
  }
  .meter span.danger {
    background: var(--danger);
  }
  .meter i {
    position: absolute;
    top: -3px;
    width: 1px;
    height: 12px;
    background: var(--body);
  }
  .specs {
    margin: 6px 0 0;
    line-height: 1.55;
    color: var(--body);
    white-space: pre-wrap;
  }
  .suppliers {
    display: grid;
    margin-top: 6px;
    border: 1px solid var(--border);
    border-radius: 8px;
    overflow: hidden;
  }
  .supplier {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 10px;
    border-bottom: 1px solid var(--border);
    background: var(--bg);
  }
  .supplier:last-child {
    border-bottom: none;
  }
  .link-row {
    height: auto;
    border-radius: 0;
    border: none;
    border-bottom: 1px solid var(--border);
    font-weight: 400;
  }
  .left {
    text-align: left;
  }
</style>
