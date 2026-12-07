<!-- Import a KiCad / EasyEDA / generic CSV BOM into a Pandora BOM (new or existing).
     Lines are grouped by value + package and matched like Pandora's own import;
     confirmed matches are remembered in Pandora for next time. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { api, type LineInput, type PandoraProject, type Part } from "./api";
  import { money } from "./format";
  import { FIELD_LABELS, guessMapping, matchBom, parseDelimited, type Field, type ImportRow, type Mapping } from "./match";
  import PartPicker from "./PartPicker.svelte";
  import { editBom, pandora, toast } from "./stores.svelte";
  import Icon from "./ui/Icon.svelte";

  let {
    project = null,
    onclose,
    ondone,
  }: {
    /** Import into this BOM; null creates a new one. */
    project?: PandoraProject | null;
    onclose: () => void;
    ondone?: (bomId: number) => void;
  } = $props();

  let text = $state("");
  let fileName = $state("");
  let name = $state("");
  let mapping = $state<Mapping>({});
  let replace = $state(false);
  let dragging = $state(false);
  /** User overrides by group key: chosen part (or null = keep as free text), qty. */
  let picks = $state<Record<string, { partId: number | null } | undefined>>({});
  let qtys = $state<Record<string, number>>({});
  let editing = $state<string | null>(null);
  let filter = $state<"all" | "attention">("all");
  let draft = $state("");

  const table = $derived(text.trim() ? parseDelimited(text) : []);
  const headers = $derived(table[0] ?? []);
  const body = $derived(table.slice(1));
  const rows = $derived(pandora.snapshot && body.length ? matchBom(body, mapping, pandora.snapshot) : []);
  const parts = $derived(new Map((pandora.snapshot?.parts ?? []).map((p) => [p.id, p])));

  const resolved = $derived(
    rows.map((r) => {
      const o = picks[r.key];
      const partId = o ? o.partId : r.partId;
      const qty = qtys[r.key] ?? r.qty;
      const part = partId != null ? (parts.get(partId) ?? null) : null;
      return { r, part, qty, overridden: o !== undefined };
    }),
  );
  const counts = $derived({
    matched: resolved.filter((x) => x.part).length,
    attention: resolved.filter((x) => !x.part).length,
    short: resolved.filter((x) => x.part && x.part.available < x.qty).length,
    cost: resolved.reduce((s, x) => s + (x.part?.unitPriceInr ?? 0) * x.qty, 0),
  });
  const shown = $derived(filter === "all" ? resolved : resolved.filter((x) => !x.part || x.r.status === "ambiguous"));
  const ready = $derived(rows.length > 0 && (mapping.value != null || mapping.supplierPn != null) && (project || name.trim()));

  function load(t: string, file = "") {
    text = t;
    fileName = file;
    picks = {};
    qtys = {};
    const rows = parseDelimited(t);
    mapping = guessMapping(rows[0] ?? []);
    if (!project && !name) name = file.replace(/\.(csv|tsv|txt)$/i, "").replace(/[-_]?bom$/i, "").replace(/[_-]+/g, " ").trim();
  }

  // The window receives OS file drops (not the HTML drop zone), so listen there.
  onMount(() => {
    const un = getCurrentWebview().onDragDropEvent(async (e) => {
      const p = e.payload;
      if (p.type === "enter" || p.type === "over") dragging = true;
      else if (p.type === "leave") dragging = false;
      else if (p.type === "drop") {
        dragging = false;
        const path = p.paths.find((x) => /\.(csv|tsv|txt)$/i.test(x));
        if (!path) return;
        try {
          load(await api.readTextFile(path), path.split(/[\\/]/).pop() ?? "");
        } catch (err) {
          toast(String(err), "error");
        }
      }
    });
    return () => un.then((f) => f());
  });

  async function readFile(f: File | undefined) {
    if (!f) return;
    load(await f.text(), f.name);
  }

  function pick(r: ImportRow, part: Part | null) {
    picks[r.key] = { partId: part?.id ?? null };
    editing = null;
  }

  function setMap(f: Field, v: string) {
    mapping = { ...mapping, [f]: v === "" ? undefined : Number(v) };
  }

  async function commit() {
    const lines: LineInput[] = resolved.map(({ r, part, qty }) => ({
      partId: part?.id ?? null,
      rawText: part ? null : r.rawText || r.value,
      refDes: r.refs.join(", ") || null,
      requiredQty: Math.max(1, Math.round(qty)),
    }));
    const remember: [string, number][] = resolved.flatMap(({ r, part }) =>
      part ? r.keys.map((k) => [k, part.id] as [string, number]) : [],
    );
    if (project) {
      const res = await editBom(
        { op: "addLines", projectId: project.id, lines, replace, remember },
        `Imported ${lines.length} lines into ${project.name}`,
      );
      if (res !== undefined) {
        ondone?.(project.id);
        onclose();
      }
    } else {
      const id = await editBom({ op: "createProject", name: name.trim(), notes: null, lines, remember }, `Created ${name.trim()}`);
      if (id != null) {
        ondone?.(id);
        onclose();
      }
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && !editing && onclose()} />

<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class="sheet" class:tall={headers.length > 0} role="dialog" aria-modal="true" aria-label="Import BOM">
    <header>
      <div class="grow">
        <h2>{project ? `Import into ${project.name}` : "New BOM from file"}</h2>
        <p class="muted">KiCad, EasyEDA/JLC or any CSV with references, value and footprint. Matches are remembered in Pandora.</p>
      </div>
      <button class="icon ghost" onclick={onclose} aria-label="Close"><Icon name="x" size={16} /></button>
    </header>

    {#if !rows.length && !headers.length}
      <label
        class="drop"
        class:on={dragging}
        ondragover={(e) => {
          e.preventDefault();
          dragging = true;
        }}
        ondragleave={() => (dragging = false)}
        ondrop={(e) => {
          e.preventDefault();
          dragging = false;
          readFile(e.dataTransfer?.files[0]);
        }}
      >
        <input type="file" accept=".csv,.tsv,.txt" hidden onchange={(e) => readFile(e.currentTarget.files?.[0])} />
        <div class="icon-wrap"><Icon name="upload" size={20} /></div>
        <strong>Drop a BOM file or click to choose</strong>
        <span class="faint">.csv · .tsv · KiCad “Generate BOM” / EasyEDA export</span>
      </label>
      <div class="or faint">or paste it</div>
      <textarea
        rows="6"
        bind:value={draft}
        placeholder={'"Reference","Value","Footprint","Qty"\n"R1,R2","10k","Resistor_SMD:R_0603_1608Metric","2"'}
        onpaste={(e) => {
          const t = e.clipboardData?.getData("text");
          if (t) {
            e.preventDefault();
            load(t, "");
          }
        }}
      ></textarea>
    {:else}
      <div class="config">
        {#if !project}
          <label class="field name">
            <span class="faint">BOM name</span>
            <input bind:value={name} placeholder="e.g. Sensor hub v0.2" />
          </label>
        {/if}
        <div class="maps">
          {#each ["refs", "value", "footprint", "qty", "supplierPn", "description", "dnp"] as const as f}
            <label class="field">
              <span class="faint">{FIELD_LABELS[f]}</span>
              <select value={mapping[f] ?? ""} onchange={(e) => setMap(f, e.currentTarget.value)}>
                <option value="">—</option>
                {#each headers as h, i}<option value={i}>{h || `Column ${i + 1}`}</option>{/each}
              </select>
            </label>
          {/each}
        </div>
      </div>

      <div class="summary">
        <span class="file faint truncate"><Icon name="file" size={13} />{fileName || "Pasted BOM"} · {body.length} rows → {rows.length} lines</span>
        <div class="grow"></div>
        <span class="badge ok">{counts.matched} matched</span>
        {#if counts.attention}<span class="badge warn">{counts.attention} to review</span>{/if}
        {#if counts.short}<span class="badge danger">{counts.short} short</span>{/if}
        <span class="mono cost">{money(counts.cost)}</span>
        <div class="seg">
          <button class:on={filter === "all"} onclick={() => (filter = "all")}>All</button>
          <button class:on={filter === "attention"} onclick={() => (filter = "attention")}>Needs a look</button>
        </div>
      </div>

      <div class="review panel">
        {#if mapping.value == null && mapping.supplierPn == null}
          <p class="faint pad">Pick which column holds the <strong>Value</strong> (or a supplier part number) to match parts.</p>
        {:else}
          <table>
            <thead>
              <tr><th>BOM line</th><th>Refs</th><th class="num">Qty</th><th>Inventory part</th><th class="num">Stock</th></tr>
            </thead>
            <tbody>
              {#each shown as { r, part, qty, overridden } (r.key)}
                <tr>
                  <td>
                    <div class="two">
                      <span class="truncate">{r.value || r.supplierPn}</span>
                      <span class="faint truncate">{[r.footprint.split(":").pop(), r.value ? r.supplierPn : ""].filter(Boolean).join(" · ") || "—"}</span>
                    </div>
                  </td>
                  <td class="refs mono faint truncate" title={r.refs.join(", ")}>{r.refs.join(", ") || "—"}</td>
                  <td class="num">
                    <input class="qty" type="number" min="1" value={qty} onchange={(e) => (qtys[r.key] = Number(e.currentTarget.value) || 1)} />
                  </td>
                  <td class="match">
                    {#if editing === r.key}
                      <PartPicker
                        compact
                        autofocus
                        candidates={r.candidates}
                        allowText={false}
                        placeholder="Search inventory…"
                        onpick={(p) => pick(r, p)}
                      />
                      <div class="row actions">
                        <button class="sm ghost" onclick={() => pick(r, null)}>Keep as unstocked</button>
                        <button class="sm ghost" onclick={() => (editing = null)}>Cancel</button>
                      </div>
                    {:else}
                      <button class="chosen" onclick={() => (editing = r.key)}>
                        {#if part}
                          <span class="dot-ok"></span>
                          <span class="two grow">
                            <span class="truncate">{part.name}</span>
                            <span class="faint truncate">{overridden ? "chosen by you" : r.via}{part.location ? ` · ${part.location}` : ""}</span>
                          </span>
                        {:else if r.status === "ambiguous" && !overridden}
                          <span class="dot-warn"></span>
                          <span class="two grow">
                            <span>{r.candidates.length} possible part{r.candidates.length === 1 ? "" : "s"}</span>
                            <span class="faint">click to choose</span>
                          </span>
                        {:else}
                          <span class="dot-none"></span>
                          <span class="two grow">
                            <span class="muted">Not stocked</span>
                            <span class="faint">added as text · click to match</span>
                          </span>
                        {/if}
                        <Icon name="edit" size={12} />
                      </button>
                    {/if}
                  </td>
                  <td class="num mono" class:short={part && part.available < qty}>{part ? part.available : "—"}</td>
                </tr>
              {:else}
                <tr><td colspan="5" class="faint pad">Everything matched.</td></tr>
              {/each}
            </tbody>
          </table>
        {/if}
      </div>
    {/if}

    <footer>
      {#if !headers.length && draft.trim()}
        <button class="primary" onclick={() => load(draft, "")}>Continue <Icon name="chevronRight" size={14} /></button>
      {/if}
      {#if headers.length}
        <button class="ghost" onclick={() => { load(""); draft = ""; }}><Icon name="arrowLeft" size={14} /> Other file</button>
      {/if}
      <div class="grow"></div>
      {#if project?.lines.length && rows.length}
        <label class="replace">
          <input type="checkbox" bind:checked={replace} />
          Replace the {project.lines.length} existing lines
        </label>
      {/if}
      <button onclick={onclose}>Cancel</button>
      <button class="primary" disabled={!ready || pandora.saving} onclick={commit}>
        {#if pandora.saving}Saving…{:else}{project ? `Add ${rows.length} lines` : `Create BOM · ${rows.length} lines`}{/if}
      </button>
    </footer>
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
    animation: fade 0.12s ease-out;
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  .sheet {
    width: min(1040px, 94vw);
    max-height: 90vh;
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 14px;
    box-shadow: 0 24px 64px rgb(0 0 0 / 0.6);
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 18px 20px;
    min-height: 0;
  }
  .sheet.tall {
    height: min(760px, 90vh);
  }
  header {
    display: flex;
    gap: 12px;
    align-items: flex-start;
  }
  header p {
    margin: 3px 0 0;
    font-size: 12.5px;
  }
  .drop {
    display: grid;
    justify-items: center;
    gap: 6px;
    padding: 40px 20px;
    border: 1px dashed var(--border-strong, #3a3a3a);
    border-radius: 12px;
    cursor: pointer;
    transition:
      border-color 0.15s,
      background 0.15s;
  }
  .drop:hover,
  .drop.on {
    border-color: var(--link);
    background: color-mix(in srgb, var(--link) 6%, transparent);
  }
  .drop .icon-wrap {
    width: 40px;
    height: 40px;
    display: grid;
    place-items: center;
    border-radius: 10px;
    background: var(--surface-2);
  }
  .or {
    text-align: center;
    font-size: 12px;
  }
  textarea {
    font-family: var(--mono);
    font-size: 12px;
  }
  .config {
    display: flex;
    gap: 12px;
    align-items: flex-end;
    flex-wrap: wrap;
  }
  .field {
    display: grid;
    gap: 4px;
    font-size: 12px;
  }
  .field.name input {
    width: 240px;
  }
  .maps {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .maps select {
    width: 128px;
    height: 30px;
  }
  .summary {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .file {
    display: flex;
    gap: 6px;
    align-items: center;
    font-size: 12.5px;
  }
  .cost {
    margin: 0 6px;
    color: var(--ink);
  }
  .review {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .pad {
    padding: 16px;
    text-align: center;
  }
  .two {
    display: grid;
    line-height: 16px;
    min-width: 0;
  }
  .two .faint {
    font-size: 11.5px;
  }
  td {
    max-width: 260px;
  }
  .refs {
    max-width: 150px;
    font-size: 11.5px;
  }
  .qty {
    width: 60px;
    height: 26px;
    text-align: right;
  }
  .match {
    width: 330px;
    max-width: 330px;
  }
  .chosen {
    width: 100%;
    height: auto;
    min-height: 36px;
    justify-content: flex-start;
    gap: 8px;
    padding: 3px 8px;
    border-color: transparent;
    background: transparent;
    font-weight: 400;
    text-align: left;
    color: var(--faint);
  }
  .chosen:hover {
    border-color: var(--border);
    background: var(--surface);
  }
  .chosen .two span:first-child {
    color: var(--ink);
  }
  .dot-ok,
  .dot-warn,
  .dot-none {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex: none;
    background: var(--ok);
  }
  .dot-warn {
    background: var(--warn);
  }
  .dot-none {
    background: var(--faint);
  }
  .actions {
    margin-top: 4px;
    gap: 4px;
  }
  .short {
    color: var(--danger);
  }
  footer {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .replace {
    display: flex;
    gap: 6px;
    align-items: center;
    margin-right: 8px;
    font-size: 13px;
    color: var(--body);
  }
</style>
