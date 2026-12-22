+++
severity = "error"
summary = "Two files serve the same address."
help = "Remove one of the files or rename it."
+++

The path of a file under `src/routes` is its address. `about.ts` and `about/index.ts` both answer `/about`.

```ts wrong
// src/routes/about.ts
export const page = 1;
// src/routes/about/index.ts
export const page = 2;
```

```ts right
// src/routes/about.ts
export const page = 1;
// src/routes/contact.ts
export const page = 2;
```
