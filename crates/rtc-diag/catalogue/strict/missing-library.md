+++
severity = "error"
summary = "The code names a type or a value of the library of TypeScript that rt does not have."
help = "Use what the message names, or a module of rt."
+++

The library of TypeScript declares what a browser has: the document, its elements, its storage, `XMLHttpRequest`. An executable of rt runs on a server, where there is no page. rt has the web standards a server uses, such as `fetch`, `URL`, `Headers` and the streams.

The message says what takes the place of the name when rt has it in another form.

```ts wrong
const request = new XMLHttpRequest();
export { request };
```

```ts right
const request = new Request("https://example.com/orders");
export { request };
```
