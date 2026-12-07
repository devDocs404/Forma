// Typed wrappers over the Tauri commands in src-tauri/src/commands.rs.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type Adhesion = "none" | "skirt" | "brim";

export interface PrintSettings {
  infillPercent: number;
  wallCount: number;
  nozzleDiameterMm: number;
  layerHeightMm: number;
  topLayers: number;
  bottomLayers: number;
  scale: number;
  lineOverlapPercent: number;
  adhesion: Adhesion;
  brimWidthMm: number;
  firstLayerHeightMm: number;
  calibrationFactor: number;
}

export interface Project {
  id: number;
  name: string;
  description: string;
  notes: string;
  archived: boolean;
  materialId: number | null;
  settings: PrintSettings;
  pandoraProjectId: number | null;
  createdAt: number;
  updatedAt: number;
  fileCount: number;
}

export interface MeshStats {
  version: number;
  triangles: number;
  vertices: number;
  bboxMin: [number, number, number];
  bboxMax: [number, number, number];
  surfaceArea: number;
  volume: number;
  inverted: boolean;
  areaUp: number;
  areaDown: number;
  areaSide: number;
  footprintPerimeter: number;
  footprintArea: number;
}

export type FileStatus = "pending" | "ready" | "error" | "missing";

export interface FileRecord {
  id: number;
  projectId: number;
  path: string;
  name: string;
  format: string;
  sizeBytes: number;
  mtimeMs: number;
  hash: string | null;
  status: FileStatus;
  error: string | null;
  stats: MeshStats | null;
  materialId: number | null;
  slicerWeightG: number | null;
  addedAt: number;
  analyzedAt: number | null;
}

export interface Estimate {
  geometricVolumeMm3: number;
  shellVolumeMm3: number;
  infillVolumeMm3: number;
  overlapVolumeMm3: number;
  adhesionVolumeMm3: number;
  materialVolumeMm3: number;
  weightG: number;
}

export interface FileSummary extends FileRecord {
  effectiveMaterialId: number | null;
  estimate: Estimate | null;
  weightG: number | null;
  weightSource: "slicer" | "estimate" | null;
  filamentCost: number | null;
  supplierCost: number | null;
}

export interface MaterialTotal {
  materialId: number | null;
  name: string;
  color: string;
  supplierRate: number;
  weightG: number;
  filamentCost: number;
  supplierCost: number;
  files: number;
}

export interface Totals {
  files: number;
  analyzed: number;
  pending: number;
  errors: number;
  missing: number;
  volumeMm3: number;
  weightG: number;
  filamentCost: number;
  supplierCost: number;
  unpricedFiles: number;
  slicerFiles: number;
  slicerWeightG: number;
  slicerEstimateG: number;
}

export interface ProjectSummary {
  project: Project;
  files: FileSummary[];
  totals: Totals;
  byMaterial: MaterialTotal[];
}

export interface ProjectOverview {
  project: Project;
  totals: Totals;
  materials: MaterialTotal[];
}

export interface Material {
  id: number;
  name: string;
  kind: string;
  brand: string;
  color: string;
  density: number;
  spoolWeightG: number;
  spoolPrice: number;
  remainingG: number;
  supplierRate: number;
  isDefault: boolean;
}

// ---- Pandora (read-only inventory) ----

export interface SupplierLink {
  supplier: string;
  partNumber: string | null;
  url: string | null;
  unitPrice: number | null;
  currency: string | null;
}

export interface Part {
  id: number;
  name: string;
  category: string;
  value: string | null;
  package: string | null;
  location: string | null;
  specs: string | null;
  notes: string | null;
  quantity: number;
  minStock: number;
  reserved: number;
  available: number;
  lowStock: boolean;
  unitPriceInr: number | null;
  suppliers: SupplierLink[];
}

export interface BomLine {
  id: number;
  partId: number | null;
  refDes: string | null;
  rawText: string | null;
  requiredQty: number;
}

export interface PandoraProject {
  id: number;
  name: string;
  status: string;
  notes: string | null;
  updatedAt: number;
  lines: BomLine[];
}

export interface Snapshot {
  syncedAt: number;
  parts: Part[];
  projects: PandoraProject[];
}

export interface PandoraConfig {
  url: string;
  hasToken: boolean;
}

export const api = {
  projectOverviews: (includeArchived = false) =>
    invoke<ProjectOverview[]>("project_overviews", { includeArchived }),
  createProject: (name: string) => invoke<Project>("create_project", { name }),
  updateProject: (p: Pick<Project, "id" | "name" | "description" | "notes" | "archived">) =>
    invoke<Project>("update_project", p),
  setProjectSettings: (id: number, materialId: number | null, settings: PrintSettings) =>
    invoke<Project>("set_project_settings", { id, materialId, settings }),
  linkPandoraProject: (id: number, pandoraProjectId: number | null) =>
    invoke<Project>("link_pandora_project", { id, pandoraProjectId }),
  deleteProject: (id: number) => invoke<void>("delete_project", { id }),
  projectSummary: (id: number) => invoke<ProjectSummary>("project_summary", { id }),
  importPaths: (projectId: number, paths: string[]) =>
    invoke<FileRecord[]>("import_paths", { projectId, paths }),
  removeFiles: (ids: number[]) => invoke<void>("remove_files", { ids }),
  setFileMaterial: (id: number, materialId: number | null) =>
    invoke<void>("set_file_material", { id, materialId }),
  setSlicerWeight: (id: number, grams: number | null) =>
    invoke<void>("set_slicer_weight", { id, grams }),
  checkFiles: (projectId: number) => invoke<number>("check_files", { projectId }),
  /** Raw triangle soup, 9 floats per triangle. */
  getMesh: async (fileId: number) =>
    new Float32Array(await invoke<ArrayBuffer>("get_mesh", { fileId })),
  listMaterials: () => invoke<Material[]>("list_materials"),
  saveMaterial: (material: Material) => invoke<Material>("save_material", { material }),
  deleteMaterial: (id: number) => invoke<void>("delete_material", { id }),
  pandoraConfig: () => invoke<PandoraConfig>("pandora_config"),
  pandoraSaveConfig: (url: string, token: string | null) =>
    invoke<void>("pandora_save_config", { url, token }),
  pandoraSnapshot: () => invoke<Snapshot | null>("pandora_snapshot"),
  pandoraSync: () => invoke<Snapshot>("pandora_sync"),
};

export const onFileUpdated = (cb: (f: FileRecord) => void): Promise<UnlistenFn> =>
  listen<FileRecord>("file-updated", (e) => cb(e.payload));
