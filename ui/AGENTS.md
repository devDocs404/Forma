# ui/ (Svelte 5 + TypeScript + three.js)
- Svelte 5 **runes** only (`$state`, `$derived`, `$effect`, `$props`). Shared state lives in `*.svelte.ts` (`lib/stores.svelte.ts`: route, materials, Pandora snapshot, toasts and dialogs). No Svelte 4 stores or `export let`.
- All backend calls go through `lib/api.ts` (typed `invoke` wrappers). Its types mirror the Rust camelCase structs; keep them in sync.
- Layout: `views/` holds the screens (prints, inventory, project tabs Models/BOM/Cost, Settings). `lib/` holds components and logic (`viewer.ts` = three.js, render on demand, **Z-up**; `quote.svelte.ts` = quote maths; `match.ts` = BOM matching; `ui/` = palette, icons, overlays).
- Style: Geist design language, CSS variables in `src/app.css`, Geist fonts from `@fontsource`. Format money with `lib/format.ts` (₹).
- Navigation: two sections (Prints, Inventory) with sub-tabs, Ctrl+K command palette, and back/forward via the route in `stores.svelte.ts`.
- Check with `npm run check`. There are no UI unit tests, so test in `npm run tauri dev`.
