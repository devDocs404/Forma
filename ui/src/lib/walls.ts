// Wall-thickness check against the design rule in print settings (supplier: 1.6 mm, at least 1.2 mm).
import type { MeshStats, PrintSettings } from "./api";

const BIN_MM = 0.1;
/** A model is flagged once this share of its surface is thinner than a limit. */
export const FLAG_SHARE = 0.01;

export type WallLevel = "ok" | "warn" | "thin" | "unknown";
export interface WallCheck {
  level: WallLevel;
  /** Thinnest wall at print scale, mm. */
  minMm: number | null;
  /** Share (0–1) of the surface thinner than the minimum / preferred wall. */
  belowMin: number;
  belowPreferred: number;
}

function shareBelow(stats: MeshStats, mm: number, scale: number): number {
  const t = stats.thickness;
  if (!t || t.measuredArea <= 0) return 0;
  const bins = Math.min(t.hist.length, Math.round(mm / scale / BIN_MM));
  let a = 0;
  for (let i = 0; i < bins; i++) a += t.hist[i];
  return a / t.measuredArea;
}

export function wallCheck(stats: MeshStats | null | undefined, s: PrintSettings): WallCheck {
  if (!stats?.thickness) return { level: "unknown", minMm: null, belowMin: 0, belowPreferred: 0 };
  const scale = s.scale > 0 ? s.scale : 1;
  const preferred = s.preferredWallMm ?? 1.6;
  const min = s.minWallMm ?? 1.2;
  const belowMin = shareBelow(stats, min, scale);
  const belowPreferred = shareBelow(stats, preferred, scale);
  const level: WallLevel = belowMin >= FLAG_SHARE ? "thin" : belowPreferred >= FLAG_SHARE ? "warn" : "ok";
  const minMm = stats.thickness.minMm == null ? null : stats.thickness.minMm * scale;
  return { level, minMm, belowMin, belowPreferred };
}
