# Contract: reserved `/_rt/` paths

Every path under `/_rt/` belongs to rt (the prefix is a constant of `rt-names`, 001). Applications cannot declare routes
under it (`route::reserved`). Paths marked "restricted" answer only to the addresses of `observability.allow` (D-037).

| Path | Owner | Default | Access |
| --- | --- | --- | --- |
| `/_rt/health` | 053 (readiness from 054), D-037 | on | restricted |
| `/_rt/live` | 053, D-037 | on | restricted |
| `/_rt/metrics` | 053 | on | restricted |
| `/_rt/config` | 039 | off until `observability.config` | restricted, secrets masked |
| `/_rt/jobs` | 044 | on | restricted |
| `/_rt/debug/profile` | 053 | off | restricted |
| `/_rt/debug/heap` | 053 | off | restricted |
| `/_rt/vitals` | 053 | off | public, rate-limited |
| `/_rt/client-errors` | 053 | off | public, rate-limited |
| `/_rt/fn/<hash>`, `/_rt/fn` | 044 | on | public (functions), restricted (list) |
| `/_rt/img` | 051 | off until configured | public, allow-listed sources |
| `/_rt/dev/ws`, `/_rt/dev/client.js` | 041 | development builds only | loopback |
| `/_a/<asset>` | 045 | on | public |

`/_rt/health` and `/_rt/live` answer `GET` and `HEAD` with a word of plain text: `ready`, `starting`, `stopping` or
`alive`. Another method gets 405, and an address that is not in `observability.allow` gets 403. Behind a proxy of
`server.trust_proxy` the address is the one that the proxy says.
