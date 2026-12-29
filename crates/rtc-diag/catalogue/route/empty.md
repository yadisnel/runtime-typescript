+++
severity = "error"
summary = "A route file exports no function for a method."
help = "Export a function named `GET`, `HEAD`, `POST`, `PUT`, `PATCH`, `DELETE` or `OPTIONS`, or move the file out of `src/routes/`."
+++

The server calls the functions that a file of `src/routes/` exports with the name of a method, in capitals. A file without
any would answer 405 to every request. What several routes share goes in another folder of `src/`.

```ts wrong
// src/routes/hello.ts
export function get(): Response {
  return new Response("hello");
}
```

```ts right
// src/routes/hello.ts
export function GET(): Response {
  return new Response("hello");
}
```
