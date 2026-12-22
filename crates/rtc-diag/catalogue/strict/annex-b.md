+++
severity = "error"
summary = "The code uses a member that ECMAScript keeps only for old web pages."
help = "Use the member that the message names."
+++

`substr`, `escape`, `getYear`, `trimLeft` and the methods of a string that write HTML are in Annex B of ECMAScript. Browsers keep them for pages written long ago, and rt does not have them. The message says what to use instead.

`substr` takes a start and a length. Its replacement `slice` takes a start and an end.

```ts wrong
const line = "  total";
const word = line.trimLeft();
export { word };
```

```ts right
const line = "  total";
const word = line.trimStart();
export { word };
```
