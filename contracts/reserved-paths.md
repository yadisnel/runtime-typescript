# Contract: reserved `/_rt/` paths

Every path under `/_rt/` belongs to rt (the prefix is a constant of `rt-names`). Applications cannot declare routes
under it (`route::reserved`), except the two that a file of theirs turns on: `src/routes/_rt/img.ts`, whose methods are
`imageRoute(…)`, and `src/routes/_rt/storage/[...key].ts`, whose methods are `localRoute(…)`. Another handler there is
`route::reserved` as well. Paths marked "restricted" answer only to the addresses of `observability.allow`.

| Path | Default | Access |
| --- | --- | --- |
| `/_rt/health` | on | restricted |
| `/_rt/live` | on | restricted |
| `/_rt/metrics` | on | restricted |
| `/_rt/config` | off until `observability.config` | restricted, secrets masked |
| `/_rt/jobs` | on | restricted |
| `/_rt/debug/profile` | off | restricted |
| `/_rt/debug/heap` | off | restricted |
| `/_rt/vitals` | off until `observability.rum` | public, rate-limited |
| `/_rt/client-errors` | off until `observability.errors` | public, rate-limited |
| `/_rt/fn/<hash>`, `/_rt/fn` | on | public (functions), restricted (list) |
| `/_rt/img` | off until `imageRoute` is in a route | public, allow-listed sources |
| `/_rt/storage/<key>` | off until a route has `localRoute` | public, signed addresses |
| `/_rt/dev/ws`, `/_rt/dev/client.js` | development builds only | loopback |
| `/_a/<asset>` | on | public |
| `/sw.js` | off until the first layout has `serviceWorker` | public |

`/_rt/health` and `/_rt/live` answer `GET` and `HEAD` with a word of plain text: `ready`, `starting`, `stopping` or
`alive`. Another method gets 405, and an address that is not in `observability.allow` gets 403. Behind a proxy of
`server.trust_proxy` the address is the one that the proxy says.
