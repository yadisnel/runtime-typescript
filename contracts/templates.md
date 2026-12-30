# Contract: project templates

Every template also has the files for coding agents: `AGENTS.md`, `CLAUDE.md` and `.mcp.json`,
and the skills in `.claude/skills/` and `.agents/skills/`. `rt init`
leaves out the example and its test when one of the two exists, because the test needs the handler of the example.

| Template | Files |
| --- | --- |
| `minimal` | `rt.toml`, `rt-env.d.ts`, `tsconfig.json`, `.gitignore`, `README.md`, `Dockerfile`, `src/main.ts` (a `fetch` handler), `tests/main.test.ts` |
| `api` | the `minimal` files without `src/main.ts`, plus `src/routes/index.ts`, `src/routes/api/health.ts`, `src/routes/api/items/[id].ts`, `src/middleware.ts`, `src/config.ts`, `migrations/0001_init.sql`, `tests/items.test.ts` |
| `fullstack` | the `api` files with `src/routes/index.tsx` in place of `src/routes/index.ts`, plus `src/routes/_layout.tsx`, `src/components/Counter.tsx` (an island), `src/server/items.server.ts` (a query and an action), `assets/logo.svg`, `assets/global.css`, `tests/pages.test.ts` |
