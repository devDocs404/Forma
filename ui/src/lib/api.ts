// Typed wrappers over the Tauri commands in src-tauri/src/commands.rs.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface PrintSettings {
  infillPercent: number;
  wallCount: number;
  nozzleDiameterMm: number;
  layerHeightMm: number;
  topLayers: number;
  bottomLayers: number;
  scale: number;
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
  createdAt: number;
  updatedAt: number;
  fileCount: number;
}

export interface MeshStats {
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
  addedAt: number;
  analyzedAt: number | null;
}

export interface Estimate {
  geometricVolumeMm3: number;
  shellVolumeMm3: number;
  infillVolumeMm3: number;
  materialVolumeMm3: number;
  weightG: number;
  cost: number;
}

export interface FileSummary extends FileRecord {
  effectiveMaterialId: number | null;
  estimate: Estimate | null;
}

export interface MaterialTotal {
  materialId: number | null;
  name: string;
  color: string;
  weightG: number;
  cost: number;
  files: number;
}

export interface ProjectSummary {
  project: Project;
  files: FileSummary[];
  totalFiles: number;
  analyzedFiles: number;
  pendingFiles: number;
  errorFiles: number;
  missingFiles: number;
  totalVolumeMm3: number;
  totalWeightG: number;
  totalCost: number;
  byMaterial: MaterialTotal[];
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
  isDefault: boolean;
}

export interface Dashboard {
  projectCount: number;
  fileCount: number;
  totalWeightG: number;
  totalCost: number;
  recentProjects: Project[];
}

export const api = {
  dashboard: () => invoke<Dashboard>("dashboard"),
  listProjects: (includeArchived = false) => invoke<Project[]>("list_projects", { includeArchived }),
  createProject: (name: string) => invoke<Project>("create_project", { name }),
  updateProject: (p: Pick<Project, "id" | "name" | "description" | "notes" | "archived">) =>
    invoke<Project>("update_project", p),
  setProjectSettings: (id: number, materialId: number | null, settings: PrintSettings) =>
    invoke<Project>("set_project_settings", { id, materialId, settings }),
  deleteProject: (id: number) => invoke<void>("delete_project", { id }),
  projectSummary: (id: number) => invoke<ProjectSummary>("project_summary", { id }),
  importPaths: (projectId: number, paths: string[]) =>
    invoke<FileRecord[]>("import_paths", { projectId, paths }),
  removeFiles: (ids: number[]) => invoke<void>("remove_files", { ids }),
  setFileMaterial: (id: number, materialId: number | null) =>
    invoke<void>("set_file_material", { id, materialId }),
  checkFiles: (projectId: number) => invoke<number>("check_files", { projectId }),
  /** Raw triangle soup, 9 floats per triangle. */
  getMesh: async (fileId: number) =>
    new Float32Array(await invoke<ArrayBuffer>("get_mesh", { fileId })),
  listMaterials: () => invoke<Material[]>("list_materials"),
  saveMaterial: (material: Material) => invoke<Material>("save_material", { material }),
  deleteMaterial: (id: number) => invoke<void>("delete_material", { id }),
};

export const onFileUpdated = (cb: (f: FileRecord) => void): Promise<UnlistenFn> =>
  listen<FileRecord>("file-updated", (e) => cb(e.payload));
