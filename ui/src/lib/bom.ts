// BOM costing and stock checks for a Pandora project, mirroring Pandora's rules.
import type { PandoraProject, Part, Snapshot } from "./api";

export interface BomRow {
  id: number;
  refDes: string | null;
  label: string;
  detail: string;
  part: Part | null;
  required: number;
  /** Stock usable for this project: quantity minus what *other* planned projects reserve. */
  usable: number | null;
  short: number;
  unitPrice: number | null;
  lineCost: number | null;
}

export interface BomResult {
  rows: BomRow[];
  cost: number;
  unpriced: number;
  shortLines: number;
  unmatched: number;
}

export function computeBom(project: PandoraProject, snap: Snapshot, units = 1): BomResult {
  const parts = new Map(snap.parts.map((p) => [p.id, p]));
  // This project's own reservation is counted in part.reserved while it is planned; give it back.
  const ownReserved = new Map<number, number>();
  if (project.status === "planned") {
    for (const l of project.lines) {
      if (l.partId != null) ownReserved.set(l.partId, (ownReserved.get(l.partId) ?? 0) + l.requiredQty);
    }
  }

  const rows: BomRow[] = project.lines.map((l) => {
    const part = l.partId != null ? (parts.get(l.partId) ?? null) : null;
    const required = l.requiredQty * units;
    const usable = part ? part.available + (ownReserved.get(part.id) ?? 0) : null;
    const unitPrice = part?.unitPriceInr ?? null;
    return {
      id: l.id,
      refDes: l.refDes,
      label: part?.name ?? l.rawText ?? "Unmatched line",
      detail: part ? [part.value, part.package].filter(Boolean).join(" · ") : "not linked to a part",
      part,
      required,
      usable,
      short: usable == null ? required : Math.max(0, required - usable),
      unitPrice,
      lineCost: unitPrice == null ? null : unitPrice * required,
    };
  });

  return {
    rows,
    cost: rows.reduce((s, r) => s + (r.lineCost ?? 0), 0),
    unpriced: rows.filter((r) => r.lineCost == null).length,
    shortLines: rows.filter((r) => r.short > 0).length,
    unmatched: rows.filter((r) => !r.part).length,
  };
}
