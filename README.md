# Forma

Lightweight, offline-first 3D model and printing-cost manager. Tauri 2 + Rust core + Svelte/three.js.

## Run

```powershell
npm install
npm run tauri dev      # dev window with hot reload
npm run tauri build    # installer in target/release/bundle
```

Prerequisites: Rust (stable), Node 20+, WebView2 (bundled with Windows 11).

## Layout

| Path | What |
|---|---|
| `crates/forma-core` | Everything heavy and stateful, UI-free: STL parser, mesh stats (volume, area, bbox), print estimator, content-addressed geometry cache, SQLite store + migrations, summaries |
| `src-tauri` | Thin command layer. Background analysis on rayon; one writer thread updates SQLite and emits `file-updated` |
| `ui` | Svelte 5 frontend. `lib/viewer.ts` is the three.js viewer (render-on-demand, Z-up) |
| `app-icon.png` | Source icon; regenerate the set with `npx tauri icon app-icon.png` |

## Data

`%APPDATA%\dev.forma.desktop\`: `forma.db` (SQLite, WAL), `forma.backup.db` (snapshot taken at every launch), `cache\<blake3>.mesh|.json` (parsed geometry + stats, shared across projects).

Removing a file or project only removes records. Source files are never deleted.

## Estimation model

`material = min(V, A_side·walls·nozzle + A_up·top·layer + A_down·bottom·layer) + (V − shell)·infill`, times the calibration factor, times density.
`A_up/A_down/A_side` are projected areas from triangle normals. This is an approximation: it leaves out supports, brim and the infill pattern. The UI labels geometric volume and estimated material separately.

## Tests and benchmarks

```powershell
cargo test -p forma-core
cargo run --release -p forma-core --example bench -- path\to\big.stl
npm run check
```

Baseline (synthetic sphere, release): 8M triangles / 400 MB takes about 90 ms to hash, 85 ms to parse and 1.0 s for stats. Counting unique vertices accounts for most of that time and is the first thing to optimise.

## Phase 1 status

Done: projects (create, rename, archive, delete), STL import (files, folders, drag-drop), parallel background analysis, persistent cache, missing/modified detection (F5), viewer (views, ortho, wireframe, grid, bbox), materials CRUD, per-project print settings, per-file material override, project summary, dashboard, keyboard shortcuts.

Next: cancel/retry for imports, thumbnails, recent files/history, CSV/PDF export, 3MF/OBJ (Phase 3).
