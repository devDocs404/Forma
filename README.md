# Forma

Lightweight, offline-first 3D print cost manager and electronics inventory hub. Tauri 2 + Rust core + Svelte/three.js.

- **Prints:** projects of STL files, a filament estimate tuned against Cura, supplier quotes in ₹ (₹/g per material), slicer-weight overrides and calibration.
- **Inventory:** read-only view of the Pandora parts inventory (Turso): parts, stock, low stock, BOMs. A print project can link a Pandora BOM, so one build shows printed parts and electronics cost together.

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

`material = min(V, A_side·walls·nozzle + A_up·top·layer + A_down·bottom·layer) + (V − shell)·infill + shell·overlap% + brim`, then × calibration × density.
`A_up/A_down/A_side` are projected areas from triangle normals. The brim is `(P·w + π·w²)·h₀` around the convex hull of the bed footprint. Defaults follow Cura (20 % infill, 2 walls, 4/4 layers, 8 mm brim, 0.3 mm first layer, 3.5 % overlap). Checked against Cura: 4.78 g vs 4.9 g, and 125.7 g vs 125.3 g. A slicer weight entered per model overrides the estimate in quotes.

## Pandora

Settings → Pandora: the Turso URL plus a read-only token (`turso db tokens create <db> --read-only`). One HTTPS request (`/v2/pipeline`) reads parts, supplier links, projects and BOM lines. Reserved and available stock follow Pandora's rules. The last snapshot is kept locally for offline use.

## Tests and benchmarks

```powershell
cargo test -p forma-core
cargo run --release -p forma-core --example bench -- path\to\big.stl
npm run check
```

Baseline (synthetic sphere, release): 8M triangles / 400 MB takes about 90 ms to hash, 85 ms to parse and 1.0 s for stats. Counting unique vertices accounts for most of that time and is the first thing to optimise.

## UI

Two sections with sub-tabs: **Prints** (Projects · Materials & rates) and **Inventory** (Parts · BOMs · Low stock). A project has Models · BOM · Cost tabs. Ctrl+K searches everything. The design follows Pandora's Geist language. All amounts are in ₹.
