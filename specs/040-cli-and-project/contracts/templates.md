# Contract: project templates

| Template | Files |
| --- | --- |
| `minimal` | `rt.toml`, `rt-env.d.ts`, `tsconfig.json`, `.gitignore`, `README.md`, `src/main.ts` (a `fetch` handler), `tests/main.test.ts` |
| `api` | the `minimal` files without `src/main.ts`, plus `src/routes/index.ts`, `src/routes/api/health.ts`, `src/routes/api/items/[id].ts`, `src/middleware.ts`, `src/config.ts`, `migrations/0001_init.sql`, `tests/items.test.ts` |
| `fullstack` | the `api` files plus `src/routes/index.tsx`, `src/routes/_layout.tsx`, `src/components/Counter.tsx` (an island), `src/server/items.server.ts` (a query and an action), `assets/logo.svg`, `assets/global.css`, `tests/pages.test.ts` |
