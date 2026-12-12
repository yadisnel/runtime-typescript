# Contract: route file mapping

| File under `src/routes/` | Pattern | Kind |
| --- | --- | --- |
| `index.tsx` | `/` | page |
| `about.tsx` | `/about` | page |
| `perfil/[id].tsx` | `/perfil/:id` | page |
| `docs/[...slug].tsx` | `/docs/*slug` | page |
| `docs/[[...slug]].tsx` | `/docs` and `/docs/*slug` | page |
| `api/health.ts` | `/api/health` | endpoint |
| `(group)/x.tsx` | `/x` (the group folder is not in the URL) | page |
| `middleware.ts` | applies to its folder and below | middleware |
| `_layout.tsx` | layout of its folder and below | layout |
| `_error.tsx` | error page of its folder and below | layout |

Static segments win over parameters, parameters over catch-alls; equal patterns, whatever the parameter names, are
`route::duplicate` naming both files. A `*.test.ts` or `*.test.tsx` file under `src/routes/` is a test and a
`*.server.ts` file holds server functions; neither has a pattern.
