// BOM import: parsing CSV/KiCad BOMs and matching lines to inventory parts.
// The normalisation and matching order mirror Pandora's own BOM import
// (packages/api/src/lib/match.ts and routers/imports.ts) so both apps agree
// and share the remembered matches in `bom_match`.
import type { Part, Snapshot } from "./api";

const SI: Record<string, number> = { "": 1, G: 1e9, K: 1e3, k: 1e3, M: 1e6, m: 1e-3, n: 1e-9, p: 1e-12, u: 1e-6, µ: 1e-6, μ: 1e-6 };
const VALUE_RE = /^(\d+(?:[.,]\d+)?)([pnuµμmkKMGR]?)(\d*)\s*(f|farad|h|henry|ohms?|Ω|r)?$/i;
const SPACES_RE = /\s+/g;
const TOLERANCE_RE = /(?:\s+|\/)[±]?[\d.]+\s*%.*$|\s*±.*$|\s+\d+(?:\.\d+)?\s*[vV]\b.*$/;
const IMPERIAL_RE = /(?:^|[^0-9])(01005|0201|0402|0603|0805|1206|1210|1812|2010|2512)(?:[^0-9]|$)/;
const NON_ALNUM_RE = /[^a-z0-9]/g;

/** "10k", "10kΩ", "10000" → same key; "100nF", "0.1uF" → same key. */
export function normalizeValue(raw: string | null | undefined): string {
  if (!raw) return "";
  const cleaned = raw.trim().replace(TOLERANCE_RE, "").trim().replace(SPACES_RE, "");
  const m = VALUE_RE.exec(cleaned);
  if (!m) return raw.trim().toLowerCase().replace(SPACES_RE, " ");
  const [, intPart = "0", prefixRaw = "", fracDigits = "", unitRaw = ""] = m;
  const prefix = prefixRaw === "R" || prefixRaw === "r" ? "" : prefixRaw;
  const mult = SI[prefix] ?? SI[prefix.toLowerCase()] ?? 1;
  const num = Number.parseFloat(`${intPart.replace(",", ".")}${fracDigits ? `.${fracDigits}` : ""}`) * mult;
  const unit = unitRaw.toLowerCase().startsWith("h") ? "H" : "";
  return `${Number(num.toPrecision(6))}${unit}`;
}

/** "Resistor_SMD:R_0603_1608Metric" → "0603"; otherwise a compact lowercase token. */
export function normalizePackage(raw: string | null | undefined): string {
  if (!raw) return "";
  const afterLib = raw.includes(":") ? (raw.split(":").pop() ?? raw) : raw;
  const imperial = IMPERIAL_RE.exec(afterLib);
  if (imperial?.[1]) return imperial[1];
  return afterLib.toLowerCase().replace(NON_ALNUM_RE, "");
}

export const matchKey = (value: string | null | undefined, pkg: string | null | undefined) =>
  `${normalizeValue(value)}|${normalizePackage(pkg)}`;

/** "R1-R4, R7" → 5. */
export function countRefs(refs: string): number {
  let n = 0;
  for (const tok of refs.split(/[\s,;]+/).filter(Boolean)) {
    const range = /^([A-Za-z_]+)(\d+)-(?:[A-Za-z_]+)?(\d+)$/.exec(tok);
    n += range ? Math.max(1, Number(range[3]) - Number(range[2]) + 1) : 1;
  }
  return n;
}

// ---------------------------------------------------------------- CSV

/** Parses CSV/TSV/semicolon text with quotes. The delimiter is sniffed from the header line. */
export function parseDelimited(text: string): string[][] {
  const clean = text.replace(/^﻿/, "");
  const first = clean.split(/\r?\n/, 1)[0] ?? "";
  const counts = [",", "\t", ";"].map((d) => [d, first.split(d).length] as const);
  const delim = counts.sort((a, b) => b[1] - a[1])[0][0];
  const rows: string[][] = [];
  let row: string[] = [];
  let cell = "";
  let quoted = false;
  for (let i = 0; i < clean.length; i++) {
    const c = clean[i];
    if (quoted) {
      if (c === '"' && clean[i + 1] === '"') {
        cell += '"';
        i++;
      } else if (c === '"') quoted = false;
      else cell += c;
    } else if (c === '"') quoted = true;
    else if (c === delim) {
      row.push(cell);
      cell = "";
    } else if (c === "\n" || c === "\r") {
      if (c === "\r" && clean[i + 1] === "\n") i++;
      row.push(cell);
      rows.push(row);
      row = [];
      cell = "";
    } else cell += c;
  }
  if (cell || row.length) {
    row.push(cell);
    rows.push(row);
  }
  return rows.filter((r) => r.some((c) => c.trim()));
}

export type Field = "refs" | "value" | "footprint" | "qty" | "supplierPn" | "description" | "dnp";
export type Mapping = Partial<Record<Field, number>>;

export const FIELD_LABELS: Record<Field, string> = {
  refs: "References",
  value: "Value",
  footprint: "Footprint",
  qty: "Quantity",
  supplierPn: "Supplier part no.",
  description: "Description",
  dnp: "DNP",
};

const GUESSES: Record<Field, RegExp> = {
  refs: /^(references?|designators?|refs?|ref\s*des)$/i,
  value: /^(value|val|comment)$/i,
  footprint: /^(footprint|package|pkg|case)$/i,
  qty: /^(qty|quantity|quantity per pcb|count|#)$/i,
  supplierPn: /lcsc|supplier.*(part|pn|#)|mpn|manufacturer.*part|digi-?key|mouser|part\s*number/i,
  description: /^(description|desc|name|part)$/i,
  dnp: /^(dnp|do not populate|exclude.*bom)$/i,
};

/** KiCad, EasyEDA/JLC and generic headers → column indexes. */
export function guessMapping(headers: string[]): Mapping {
  const m: Mapping = {};
  for (const f of Object.keys(GUESSES) as Field[]) {
    const i = headers.findIndex((h, n) => GUESSES[f].test(h.trim()) && !Object.values(m).includes(n));
    if (i >= 0) m[f] = i;
  }
  return m;
}

// ---------------------------------------------------------------- matching

export type MatchStatus = "matched" | "ambiguous" | "unmatched";

export interface ImportRow {
  key: string;
  keys: string[];
  value: string;
  footprint: string;
  supplierPn: string;
  refs: string[];
  qty: number;
  rawText: string;
  status: MatchStatus;
  via: string | null;
  candidates: Part[];
  partId: number | null;
}

/** Groups identical value + package lines and matches each group to a part. */
export function matchBom(rows: string[][], map: Mapping, snap: Snapshot): ImportRow[] {
  const get = (r: string[], f: Field) => (map[f] != null ? (r[map[f]!] ?? "").trim() : "");
  type Group = Omit<ImportRow, "status" | "via" | "candidates" | "partId" | "rawText" | "keys"> & { description: string };
  const groups = new Map<string, Group>();
  for (const r of rows) {
    const dnp = get(r, "dnp").toLowerCase();
    if (dnp && dnp !== "0" && dnp !== "false" && dnp !== "no") continue;
    const description = get(r, "description");
    const value = get(r, "value") || description;
    const supplierPn = get(r, "supplierPn");
    if (!value && !supplierPn) continue;
    const footprint = get(r, "footprint");
    const refsText = get(r, "refs");
    const qtyRaw = Number.parseInt(get(r, "qty"), 10);
    const qty = Number.isFinite(qtyRaw) ? qtyRaw : Math.max(1, countRefs(refsText));
    if (qty <= 0) continue;
    const key = matchKey(value, footprint);
    const refs = refsText.split(/[\s,;]+/).filter(Boolean);
    const g = groups.get(key);
    if (g) {
      g.qty += qty;
      g.refs.push(...refs);
      g.supplierPn ||= supplierPn;
      g.description ||= description;
    } else groups.set(key, { key, value, footprint, supplierPn, refs, qty, description });
  }

  const parts = snap.parts;
  const byId = new Map(parts.map((p) => [p.id, p]));
  const remembered = new Map(snap.remembered ?? []);
  const pnMap = new Map<string, Set<number>>();
  for (const p of parts)
    for (const l of p.suppliers)
      if (l.partNumber) {
        const k = l.partNumber.trim().toLowerCase();
        pnMap.set(k, (pnMap.get(k) ?? new Set()).add(p.id));
      }
  const norm = parts.map((p) => ({ id: p.id, name: p.name.toLowerCase(), np: normalizePackage(p.package), nv: normalizeValue(p.value) }));

  return [...groups.values()].map((g) => {
    const nv = normalizeValue(g.value);
    const np = normalizePackage(g.footprint);
    const keys = [g.key, ...(g.supplierPn ? [`pn:${g.supplierPn.toLowerCase()}`] : [])];
    const rawText = [...new Set([g.value, g.footprint.split(":").pop(), g.supplierPn].filter(Boolean))].join(" · ");
    const result = (status: MatchStatus, via: string, ids: number[]): ImportRow => {
      const candidates = ids.map((id) => byId.get(id)).filter((p): p is Part => Boolean(p));
      return {
        ...g,
        keys,
        rawText,
        candidates,
        partId: status === "matched" ? (candidates[0]?.id ?? null) : null,
        status: candidates.length === 0 ? "unmatched" : status,
        via: candidates.length === 0 ? null : via,
      };
    };
    for (const k of keys) {
      const id = remembered.get(k);
      if (id !== undefined && byId.has(id)) return result("matched", "remembered", [id]);
    }
    if (g.supplierPn) {
      const ids = [...(pnMap.get(g.supplierPn.toLowerCase()) ?? [])];
      if (ids.length) return result(ids.length === 1 ? "matched" : "ambiguous", "supplier part no.", ids);
    }
    const exact = norm.filter((p) => p.nv === nv && p.np === np && nv !== "");
    if (exact.length) return result(exact.length === 1 ? "matched" : "ambiguous", "value + package", exact.map((p) => p.id));
    const needle = g.value.trim().toLowerCase();
    const loose = norm.filter(
      (p) => (nv !== "" && p.nv === nv) || (needle.length >= 3 && (p.name.includes(needle) || needle.includes(p.name))),
    );
    const only = loose.length === 1 ? loose[0] : undefined;
    if (only?.name.includes(needle) && (!np || only.np === np)) return result("matched", "name", [only.id]);
    return result("ambiguous", "name / value", loose.slice(0, 8).map((p) => p.id));
  });
}

/** Ranks parts for a free-text search: name, value, package, location, category. */
export function searchParts(parts: Part[], query: string, limit = 30): Part[] {
  const terms = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!terms.length) return parts.slice(0, limit);
  const nq = normalizeValue(query);
  const scored: [number, Part][] = [];
  for (const p of parts) {
    const hay = [p.name, p.value, p.package, p.category, p.location, ...p.suppliers.map((s) => s.partNumber)]
      .filter(Boolean)
      .join(" ")
      .toLowerCase();
    if (!terms.every((t) => hay.includes(t)) && !(nq && normalizeValue(p.value) === nq)) continue;
    const name = p.name.toLowerCase();
    const score = (name.startsWith(terms[0]) ? 0 : name.includes(terms[0]) ? 1 : 2) + (p.available > 0 ? 0 : 0.5);
    scored.push([score, p]);
  }
  return scored.sort((a, b) => a[0] - b[0] || a[1].name.localeCompare(b[1].name)).slice(0, limit).map((s) => s[1]);
}
