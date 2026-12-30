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
| `dash/@team/x.tsx` | `/dash/x`, as the prop `team` of `dash/_layout.tsx` | page |
| `(host=api.example.com)/x.ts` | `/x`, only for that host | endpoint |
| `sitemap.ts` | `/sitemap.xml` and `/sitemap-*.xml`, whose star is a number | site file |
| `robots.ts` | `/robots.txt` | site file |
| `manifest.ts` | `/manifest.webmanifest` | site file |
| `middleware.ts` | applies to its folder and below | middleware |
| `_layout.tsx` | layout of its folder and below | layout |
| `_error.tsx` | error page of its folder and below | layout |
| `_not-found.tsx`, `_forbidden.tsx`, `_unauthorized.tsx` | page of the errors 404, 403 and 401 of its folder and below | layout |
| `_loading.tsx` | what the pages of its folder and below show while they wait | layout |
| `_template.tsx` | layout that every navigation makes again | layout |
| `_global-error.tsx` | page of the errors that no other page takes | layout |

A page also answers the other methods that it exports a function for. The files of kind `layout` are around the pages of
their folder and of those below, and have no address. A site file is directly in `src/routes/`, in a group or in the
folder of a host. In any other folder, a file with that name is an endpoint.

Static segments win over parameters, parameters over catch-alls; equal patterns, whatever the parameter names, are
`route::duplicate` naming both files, unless they are of different hosts. A `*.test.ts` or `*.test.tsx` file under `src/routes/` is a test and a
`*.server.ts` file holds server functions; neither has a pattern.
