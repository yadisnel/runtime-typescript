+++
severity = "error"
summary = "Two files serve the same address."
help = "Remove one of the files or rename it."
+++

The path of a file under `src/routes` is its address. `about.ts` and `about/index.ts` both answer `/about`.

```ts wrong
// src/routes/about.ts
export const GET = (): Response => new Response("one");
// src/routes/about/index.ts
export const GET = (): Response => new Response("two");
```

```ts right
// src/routes/about.ts
export const GET = (): Response => new Response("one");
// src/routes/contact.ts
export const GET = (): Response => new Response("two");
```
