# Contract: project templates

Every template also has the files for coding agents of FR-017: `AGENTS.md`, `CLAUDE.md` and `.mcp.json`. `rt init`
leaves out the example and its test when one of the two exists, because the test needs the handler of the example.

| Template | Files |
| --- | --- |
| `minimal` | `rt.toml`, `rt-env.d.ts`, `tsconfig.json`, `.gitignore`, `README.md`, `src/main.ts` (a `fetch` handler), `tests/main.test.ts` |
| `api` | the `minimal` files without `src/main.ts`, plus `src/routes/index.ts`, `src/routes/api/health.ts`, `src/routes/api/items/[id].ts`, `src/middleware.ts`, `src/config.ts`, `migrations/0001_init.sql`, `tests/items.test.ts` |
| `fullstack` | the `api` files plus `src/routes/index.tsx`, `src/routes/_layout.tsx`, `src/components/Counter.tsx` (an island), `src/server/items.server.ts` (a query and an action), `assets/logo.svg`, `assets/global.css`, `tests/pages.test.ts` |
