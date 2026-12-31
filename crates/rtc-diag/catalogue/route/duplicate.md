+++
severity = "error"
summary = "Two routes serve the same address."
help = "Remove one of the routes or change its path."
+++

The path of a file under `src/routes` is its address. `about.ts` and `about/index.ts` both answer `/about`. The
names of the parameters do not tell two routes apart, so `/users/:id` and `/users/:name` are the same one in a list of
`router`.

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
