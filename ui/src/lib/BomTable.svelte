<!-- Stock-checked, priced BOM for one Pandora project. -->
<script lang="ts">
  import type { BomResult } from "./bom";
  import { money } from "./format";
  import { go } from "./stores.svelte";
  import Icon from "./ui/Icon.svelte";

  let { bom, units = 1 }: { bom: BomResult; units?: number } = $props();
</script>

<div class="wrap">
  <table>
    <thead>
      <tr>
        <th>Ref</th>
        <th>Part</th>
        <th>Location</th>
        <th class="num">Need{units > 1 ? ` ×${units}` : ""}</th>
        <th class="num">Usable</th>
        <th>Stock</th>
        <th class="num">Unit</th>
        <th class="num">Line</th>
      </tr>
    </thead>
    <tbody>
      {#each bom.rows as r (r.id)}
        <tr class:clickable={r.part} onclick={() => r.part && go({ view: "parts", partId: r.part.id })}>
          <td class="ref mono truncate" title={r.refDes ?? ""}>{r.refDes ?? "—"}</td>
          <td>
            <div class="part">
              <span class="truncate" class:unmatched={!r.part}>{r.label}</span>
              <span class="faint truncate">{r.detail}</span>
            </div>
          </td>
          <td class="muted">
            {#if r.part?.location}<span class="row loc"><Icon name="pin" size={12} />{r.part.location}</span>{:else}<span class="faint">—</span>{/if}
          </td>
          <td class="num">{r.required}</td>
          <td class="num">{r.usable ?? "—"}</td>
          <td>
            {#if !r.part}<span class="badge">Unmatched</span>
            {:else if r.short > 0}<span class="badge danger">Short {r.short}</span>
            {:else if r.part.lowStock}<span class="badge warn">OK · low</span>
            {:else}<span class="badge ok">In stock</span>{/if}
          </td>
          <td class="num">{r.unitPrice != null ? money(r.unitPrice) : ""}</td>
          <td class="num">{r.lineCost != null ? money(r.lineCost) : "—"}</td>
        </tr>
      {:else}
        <tr><td colspan="8" class="faint center">This BOM has no lines yet.</td></tr>
      {/each}
    </tbody>
    {#if bom.rows.length}
      <tfoot>
        <tr>
          <td colspan="6" class="muted">
            {bom.rows.length} line{bom.rows.length === 1 ? "" : "s"}
            {#if bom.shortLines}· <span class="warn">{bom.shortLines} short</span>{/if}
            {#if bom.unpriced}· <span class="faint">{bom.unpriced} without a ₹ price</span>{/if}
          </td>
          <td class="num faint">Total</td>
          <td class="num total">{money(bom.cost)}</td>
        </tr>
      </tfoot>
    {/if}
  </table>
</div>

<style>
  .wrap {
    overflow: auto;
    height: 100%;
  }
  .ref {
    max-width: 120px;
    font-size: 12px;
    color: var(--body);
  }
  .part {
    display: grid;
    line-height: 17px;
    max-width: 340px;
  }
  .part .faint {
    font-size: 12px;
  }
  .unmatched {
    font-style: italic;
    color: var(--body);
  }
  .loc {
    gap: 4px;
    font-size: 12.5px;
  }
  .center {
    text-align: center;
  }
  tfoot td {
    position: sticky;
    bottom: 0;
    background: var(--surface);
    border-bottom: none;
    border-top: 1px solid var(--border);
  }
  .total {
    font-size: 14px;
    color: var(--ink);
  }
  .warn {
    color: var(--warn);
  }
</style>
