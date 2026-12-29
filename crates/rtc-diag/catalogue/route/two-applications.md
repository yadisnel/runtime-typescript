+++
severity = "error"
summary = "A program has files in `src/routes/` and an application in `src/main.ts`."
help = "Keep one of them: the `fetch` of `src/main.ts` or the files of `src/routes/`."
+++

Both would answer the same requests. A project with files in `src/routes/` may have a `src/main.ts` for what the program
does when it starts, without a `fetch` in its default export.

```ts wrong
// src/main.ts
export default { fetch: (): Response => new Response("main") };
// src/routes/hello.ts
export function GET(): Response {
  return new Response("hello");
}
```

```ts right
// src/main.ts
console.log("ready");
// src/routes/hello.ts
export function GET(): Response {
  return new Response("hello");
}
```
