+++
severity = "error"
summary = "The address of a route is of the runtime."
help = "Rename the folder: `/_rt/` and `/_a/` are of the runtime."
+++

The runtime answers the addresses that start with `/_rt/`, such as `/_rt/health`, and serves the files of the
application at `/_a/`. A route there would never get a request.

A project turns two of them on with a file of its own: `src/routes/_rt/img.ts`, where each method is an `imageRoute(…)` of
`rt:storage`, and `src/routes/_rt/storage/[...key].ts`, where each one is a `localRoute(…)`.

```ts wrong
// src/routes/_rt/health.ts
export const GET = (): Response => new Response("well");
```

```ts right
// src/routes/health.ts
export const GET = (): Response => new Response("well");
```
