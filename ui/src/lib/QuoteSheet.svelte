<!-- Customer-facing quotation. Mounted on <body> and printed with the system
     dialog ("Save as PDF"). Margin is folded into the line prices. -->
<script lang="ts">
  import { onMount } from "svelte";
  import type { ProjectSummary } from "./api";
  import type { BomResult } from "./bom";
  import { duration, grams, money } from "./format";
  import type { Quote } from "./quote.svelte";
  import { materialById } from "./stores.svelte";

  let { summary, quote, bom, ondone }: { summary: ProjectSummary; quote: Quote; bom: BomResult | null; ondone: () => void } =
    $props();

  const q = $derived(quote.q);
  const markup = $derived(quote.subtotal > 0 ? quote.total / quote.subtotal : 1);
  const today = new Date();
  const fmt = (d: Date) => d.toLocaleDateString("en-IN", { day: "numeric", month: "short", year: "numeric" });
  const validUntil = $derived(new Date(today.getTime() + q.validDays * 86400000));
  const parts = $derived(summary.files.filter((f) => f.weightG != null));

  /** Moves the sheet to <body> so app layout and overflow don't clip it when printing. */
  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return { destroy: () => node.remove() };
  }

  onMount(() => {
    const title = document.title;
    document.title = ["Quote", q.ref, summary.project.name, q.customer].filter(Boolean).join(" - ");
    document.body.classList.add("printing-quote");
    const finish = () => {
      document.title = title;
      document.body.classList.remove("printing-quote");
      ondone();
    };
    window.addEventListener("afterprint", finish, { once: true });
    // Let the sheet render before opening the dialog.
    const t = setTimeout(() => window.print(), 150);
    return () => {
      clearTimeout(t);
      window.removeEventListener("afterprint", finish);
      document.title = title;
      document.body.classList.remove("printing-quote");
    };
  });
</script>

<div class="quote-sheet" use:portal>
  <header>
    <div>
      <h1>Quotation</h1>
      <p class="muted">{summary.project.name}</p>
    </div>
    <div class="meta">
      {#if q.ref}<div><span>Quote no.</span><b>{q.ref}</b></div>{/if}
      <div><span>Date</span><b>{fmt(today)}</b></div>
      <div><span>Valid until</span><b>{fmt(validUntil)}</b></div>
    </div>
  </header>

  <section class="parties">
    {#if q.seller}<div><span class="cap">From</span><p>{q.seller}</p></div>{/if}
    {#if q.customer}<div><span class="cap">For</span><p>{q.customer}</p></div>{/if}
  </section>

  <table class="items">
    <thead><tr><th>Item</th><th>Details</th><th class="num">Amount</th></tr></thead>
    <tbody>
      {#each quote.lines as l}
        <tr><td>{l.label}</td><td class="muted">{l.detail}{quote.units > 1 && !l.detail.includes("job") ? ` · × ${quote.units} units` : ""}</td><td class="num">{money(l.amount * markup)}</td></tr>
      {/each}
    </tbody>
    <tfoot>
      {#if quote.units > 1}
        <tr><td colspan="2">Per unit</td><td class="num">{money(quote.perUnit)}</td></tr>
      {/if}
      <tr class="grand"><td colspan="2">Total{quote.units > 1 ? ` · ${quote.units} units` : ""}</td><td class="num">{money(quote.total)}</td></tr>
    </tfoot>
  </table>

  {#if parts.length}
    <h2>Printed parts</h2>
    <table class="detail">
      <thead><tr><th>Part</th><th>Material</th><th class="num">Qty</th><th class="num">Weight each</th><th class="num">Print time each</th></tr></thead>
      <tbody>
        {#each parts as f (f.id)}
          <tr>
            <td>{f.name.replace(/\.[^.]+$/, "")}</td>
            <td>{materialById(f.effectiveMaterialId)?.name ?? "—"}</td>
            <td class="num">{f.quantity}</td>
            <td class="num">{grams(f.weightG!)}</td>
            <td class="num">{f.slicerTimeS ? duration(f.slicerTimeS) : "—"}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}

  {#if bom && bom.rows.length}
    <h2>Electronics</h2>
    <table class="detail">
      <thead><tr><th>Component</th><th>Ref</th><th class="num">Qty / unit</th></tr></thead>
      <tbody>
        {#each bom.rows as r (r.id)}
          <tr><td>{r.label}</td><td class="muted">{r.refDes ?? ""}</td><td class="num">{r.required / quote.units}</td></tr>
        {/each}
      </tbody>
    </table>
  {/if}

  {#if q.notes}
    <h2>Notes</h2>
    <p class="notes">{q.notes}</p>
  {/if}

  <footer>All amounts in Indian rupees (₹). Prices are valid until {fmt(validUntil)}.</footer>
</div>

<style>
  /* Hidden on screen; only the print output shows it. */
  .quote-sheet {
    display: none;
  }
  @media print {
    :global(body.printing-quote > *:not(.quote-sheet)) {
      display: none !important;
    }
    :global(html),
    :global(body.printing-quote) {
      height: auto !important;
      overflow: visible !important;
      background: #fff !important;
    }
    :global(body.printing-quote #app) {
      display: none !important;
    }
    @page {
      size: A4;
      margin: 16mm 14mm;
    }
    .quote-sheet {
      display: block;
      color: #111;
      background: #fff;
      font-family: var(--sans);
      font-size: 10.5pt;
      line-height: 1.45;
    }
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    border-bottom: 2px solid #111;
    padding-bottom: 10pt;
  }
  h1 {
    font-size: 22pt;
    margin: 0;
    letter-spacing: -0.02em;
    color: #111;
  }
  h2 {
    font-size: 11pt;
    margin: 18pt 0 6pt;
    color: #111;
  }
  .muted {
    color: #555;
  }
  header p {
    margin: 2pt 0 0;
    font-size: 12pt;
  }
  .meta {
    display: grid;
    gap: 2pt;
    text-align: right;
  }
  .meta span {
    color: #666;
    margin-right: 8pt;
  }
  .parties {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16pt;
    margin: 14pt 0;
  }
  .parties p {
    margin: 2pt 0 0;
    white-space: pre-wrap;
  }
  .cap {
    font-size: 8.5pt;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: #666;
  }
  table {
    width: 100%;
    border-collapse: collapse;
  }
  th {
    text-align: left;
    font-size: 8.5pt;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: #666;
    border-bottom: 1px solid #bbb;
    padding: 5pt 4pt;
    background: none;
    position: static;
    height: auto;
  }
  td {
    padding: 6pt 4pt;
    border-bottom: 1px solid #e3e3e3;
    color: #111;
    height: auto;
  }
  .num {
    text-align: right;
    font-variant-numeric: tabular-nums;
    font-family: var(--sans);
  }
  tfoot td {
    border-bottom: none;
    font-weight: 500;
  }
  .grand td {
    font-size: 13pt;
    font-weight: 700;
    border-top: 2px solid #111;
  }
  .detail td,
  .detail th {
    font-size: 9pt;
    padding: 4pt;
  }
  .notes {
    white-space: pre-wrap;
    margin: 0;
  }
  footer {
    margin-top: 22pt;
    font-size: 8.5pt;
    color: #777;
  }
</style>
