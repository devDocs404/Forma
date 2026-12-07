// Applies slicer files (G-code / sliced 3MF) to a project's models.
import { api, type FileSummary, type SlicerImport, type SlicerReport } from "./api";
import { duration, grams } from "./format";
import { materialById, toast } from "./stores.svelte";

export const SLICER_EXTENSIONS = ["gcode", "gco", "g", "3mf"];
export const isSlicerFile = (path: string) => /\.(gcode|gco|g|3mf)$/i.test(path);

/** Weight for a model: the slicer's grams, or filament length × cross-section × the model's density. */
export function reportGrams(r: SlicerReport, file: FileSummary): number | null {
  if (r.grams != null) return r.grams;
  if (r.lengthMm == null) return null;
  const density = materialById(file.effectiveMaterialId)?.density ?? 1.24;
  const radius = r.diameterMm / 2;
  return (r.lengthMm * Math.PI * radius * radius * density) / 1000;
}

const label = (r: SlicerReport, name: string) => `${r.slicer} · ${name}`;

async function applyShare(imp: SlicerImport, file: FileSummary, share: number) {
  const r = imp.report!;
  const g = reportGrams(r, file);
  await api.applySlicer(file.id, g != null ? g * share : null, r.timeS != null ? r.timeS * share : null, label(r, imp.name));
  return `${file.name.replace(/\.[^.]+$/, "")}: ${g != null ? grams(g * share) : "—"}${r.timeS ? ` · ${duration(r.timeS * share)}` : ""}`;
}

/**
 * Reads slicer files and applies the confident matches. With `target`, every
 * file goes to that model. Returns the files that matched no model.
 */
export async function loadSlicerFiles(projectId: number, paths: string[], files: FileSummary[], target?: FileSummary) {
  const results = await api.readSlicerFiles(projectId, paths);
  const byId = new Map(files.map((f) => [f.id, f]));
  const done: string[] = [];
  const unmatched: SlicerImport[] = [];
  for (const imp of results) {
    if (imp.error || !imp.report) {
      toast(`${imp.name}: ${imp.error ?? "could not read"}`, "error");
      continue;
    }
    if (target) {
      // Copies of this model on the plate, if the slicer lists objects.
      const copies = imp.assignments.find((a) => a.fileId === target.id)?.copies ?? 1;
      done.push(await applyShare(imp, target, 1 / copies));
    } else if (imp.assignments.length) {
      for (const a of imp.assignments) {
        const f = byId.get(a.fileId);
        if (f) done.push(await applyShare(imp, f, a.share));
      }
    } else unmatched.push(imp);
  }
  if (done.length) toast(done.length === 1 ? `Slicer data saved · ${done[0]}` : `Slicer data saved for ${done.length} models`, "ok");
  return unmatched;
}

/** Applies an unmatched slicer file to the model the user picked. */
export async function assignSlicerFile(imp: SlicerImport, file: FileSummary) {
  const msg = await applyShare(imp, file, 1);
  toast(`Slicer data saved · ${msg}`, "ok");
}

/** Print time per copy for a model: the slicer's, else material volume ÷ average flow. */
export function modelTime(f: FileSummary, flowMm3s: number): { s: number | null; estimated: boolean } {
  if (f.slicerTimeS) return { s: f.slicerTimeS, estimated: false };
  if (!f.estimate || flowMm3s <= 0) return { s: null, estimated: true };
  return { s: f.estimate.materialVolumeMm3 / flowMm3s, estimated: true };
}
