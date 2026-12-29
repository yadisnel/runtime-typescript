+++
severity = "error"
summary = "The export of a route has the name of a method and the server cannot call it."
help = "Make it a function that takes the `Ctx` of the request, or nothing, and gives a `Response` or a promise of one."
+++

The server calls it for each request with that method and sends the `Response` that it gives.

```ts wrong
// src/routes/hello.ts
export function GET(): string {
  return "hello";
}
```

```ts right
// src/routes/hello.ts
export function GET(): Response {
  return new Response("hello");
}
```
