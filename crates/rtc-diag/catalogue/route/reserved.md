+++
severity = "error"
summary = "The address of a route is of the runtime."
help = "Rename the folder: `/_rt/` and `/_a/` are of the runtime."
+++

The runtime answers the addresses that start with `/_rt/`, such as `/_rt/health`, and serves the files of the
application at `/_a/`. A route there would never get a request.

```ts wrong
// src/routes/_rt/health.ts
export const GET = (): Response => new Response("well");
```

```ts right
// src/routes/health.ts
export const GET = (): Response => new Response("well");
```
