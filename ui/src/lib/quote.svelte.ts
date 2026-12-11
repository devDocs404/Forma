// Job quote: printed parts (supplier rates or own printer time + filament),
// labour, electronics BOM, fixed costs and margin. All money is ₹.
import { api, type ProjectSummary, type QuoteSettings } from "./api";
import type { BomResult } from "./bom";
import { modelTime } from "./slicer";

export const BUILT_IN_DEFAULTS: QuoteSettings = {
  basis: "supplier",
  machineRate: 40,
  flowMm3s: 3,
  labourPerUnit: 0,
  fixedCost: 0,
  includeBom: true,
  marginPct: 20,
  units: 1,
  customer: "",
  notes: "",
  ref: "",
  seller: "",
  validDays: 15,
};

const DEFAULTS_KEY = "quote.defaults";

/** App-wide defaults (rates, margin); per-job fields are never stored here. */
export const quoteDefaults = $state<{ value: QuoteSettings }>({ value: { ...BUILT_IN_DEFAULTS } });

export async function loadQuoteDefaults() {
  try {
    const raw = await api.getSetting(DEFAULTS_KEY);
    if (raw) quoteDefaults.value = { ...BUILT_IN_DEFAULTS, ...JSON.parse(raw) };
  } catch {
    /* keep built-ins */
  }
}

export async function saveQuoteDefaults(q: QuoteSettings) {
  const { customer: _c, notes: _n, ref: _r, units: _u, ...rates } = q;
  quoteDefaults.value = { ...quoteDefaults.value, ...rates };
  await api.putSetting(DEFAULTS_KEY, JSON.stringify(rates));
}

export const quoteFor = (summary: ProjectSummary): QuoteSettings => ({
  ...quoteDefaults.value,
  customer: "",
  notes: "",
  ref: "",
  units: 1,
  ...(summary.project.quote ?? {}),
});

export interface QuoteLine {
  label: string;
  detail: string;
  amount: number;
}

export interface Quote {
  q: QuoteSettings;
  units: number;
  /** Per unit. */
  prints: number;
  filament: number;
  machine: number;
  labour: number;
  electronics: number;
  /** Print time for one unit, seconds, and how much of it is estimated. */
  timeS: number;
  estimatedTimeFiles: number;
  unpricedFiles: number;
  weightG: number;
  subtotal: number;
  margin: number;
  total: number;
  perUnit: number;
  lines: QuoteLine[];
}

export function computeQuote(summary: ProjectSummary, q: QuoteSettings, bom: BomResult | null): Quote {
  const units = Math.max(1, Math.round(q.units) || 1);
  let timeS = 0;
  let estimatedTimeFiles = 0;
  for (const f of summary.files) {
    if (f.weightG == null) continue;
    const t = modelTime(f, q.flowMm3s);
    if (t.s != null) timeS += t.s * Math.max(1, f.quantity ?? 1);
    if (t.estimated) estimatedTimeFiles++;
  }
  const t = summary.totals;
  const own = q.basis === "own";
  const filament = own ? t.filamentCost : 0;
  const machine = own ? (timeS / 3600) * q.machineRate : 0;
  const prints = own ? filament + machine : t.supplierCost;
  const electronics = q.includeBom && bom ? bom.cost / units : 0; // bom computed for `units`
  const labour = q.labourPerUnit;
  const subtotal = (prints + labour + electronics) * units + q.fixedCost;
  const margin = (subtotal * q.marginPct) / 100;
  const total = subtotal + margin;

  const lines: QuoteLine[] = [];
  if (own) {
    lines.push({ label: "3D-printed parts: filament", detail: `${t.weightG.toFixed(1)} g per unit`, amount: filament * units });
    lines.push({
      label: "3D-printed parts: machine time",
      detail: `${(timeS / 3600).toFixed(1)} h per unit × ₹${q.machineRate}/h`,
      amount: machine * units,
    });
  } else {
    lines.push({ label: "3D-printed parts", detail: `${summary.totals.pieces} pieces · ${t.weightG.toFixed(1)} g per unit`, amount: prints * units });
  }
  if (electronics > 0 && bom) lines.push({ label: "Electronics", detail: `${bom.rows.length} BOM lines`, amount: electronics * units });
  if (labour > 0) lines.push({ label: "Assembly & finishing", detail: `₹${labour} per unit`, amount: labour * units });
  if (q.fixedCost > 0) lines.push({ label: "Setup & delivery", detail: "per job", amount: q.fixedCost });

  return {
    q,
    units,
    prints,
    filament,
    machine,
    labour,
    electronics,
    timeS,
    estimatedTimeFiles,
    unpricedFiles: own ? 0 : t.unpricedFiles,
    weightG: t.weightG,
    subtotal,
    margin,
    total,
    perUnit: total / units,
    lines,
  };
}
