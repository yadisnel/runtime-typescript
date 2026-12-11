# Review against modern frameworks, 11-12-2026

Scope: the 66 specifications written first compared with Next.js 16 (App Router with Cache Components, read in its documentation
through Context7), React Router 7, SvelteKit 2, Astro 5 and Nuxt 4. It also checked what a web service needs in production.
The owner asked for the review on 11-12-2026 (D-039). Each finding names what was missing and where it is now
specified.

| # | Finding | Where it was missing | Fix |
| --- | --- | --- | --- |
| 1 | No data cache per function or component with tags, life profiles, `revalidateTag` and read-your-own-writes after an action | 037, 043 | 066, D-040 |
| 2 | No static shell with request-time holes in the same response (partial prerendering) | 043 | 066 |
| 3 | No preview mode for unpublished content and no static export | 043 | 066 |
| 4 | No `Link`, no prefetching, navigation reloaded the whole body | 043 | 067 |
| 5 | No page conventions: `loading`, `not-found`, `forbidden`, `unauthorized`, `global-error`, `template`, `default`; nor `notFound()`, `forbidden()`, `unauthorized()` | 006, 042 | 067 |
| 6 | No parallel or intercepting routes, no view transitions, no typed links | 006, 043 | 067 |
| 7 | No typed metadata API, title templates, canonical URLs, hreflang alternates, Open Graph and JSON-LD | 042 | 068 |
| 8 | No `sitemap.xml`, `robots.txt`, web manifest or icon conventions; no social images from JSX | 042, 045 | 068, D-043 |
| 9 | No third-party script strategies, no Early Hints, no way to fetch open fonts into a project, no service worker | 042, 045 | 068 |
| 10 | Forms could not return field errors with the submitted values, nor show pending or optimistic state | 044 | 044 |
| 11 | No scheduled jobs; several replicas would each run the same job | 044 | 044 |
| 12 | SQL typos and type mismatches were found only at run time; no row type inference or migration helpers | 036 | 036, D-045 |
| 13 | No Markdown or MDX pages and no typed content collections | 043 | 069 |
| 14 | TLS terminated by rt had no automatic certificates or OCSP stapling | 032 | 032, D-042 |
| 15 | HTTP/3 was not decided | 033 | D-041 |
| 16 | Applications could not write browser tests | 055 | 055 |
| 17 | No error-tracker reporting, real-user Web Vitals, browser error collection, live CPU profiles or size analysis | 053 | 053 |
| 18 | No passkeys, magic links or authorization policies | 047 | 047 FR-008 to FR-010 |
| 19 | No accessibility rules for JSX | 063 | 063 FR-007 and FR-008 |
| 20 | No declarative redirects, rewrites, trailing-slash policy, base path or host-based routes | 033 | 033 FR-013 and FR-014 |
| 21 | `compress` offered zstd with no implementation on the allowed list | 033 | D-044, then D-051 (`teseladb-compress`) |

Every finding is fixed in the specifications listed. During the review the owner also asked that rt have no
third-party dependency (D-046), which replaced the crate choices of D-043 and D-044 by copied and imported code
(D-051).

After the review the owner asked that a feature without the weight of its own specification become requirements and
tasks of an existing one. Forms and optimistic UI and scheduled jobs joined 044, checked SQL joined 036, automatic
HTTPS joined 032, browser tests joined 055, production insights joined 053, workspaces and module boundaries joined
059. The experimental `rtx:*` modules joined 040. The Fix column above uses the numbers after that change.
