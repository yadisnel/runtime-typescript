+++
severity = "error"
summary = "A template literal has no closing backtick."
help = "Add the backtick where the text ends."
+++

Everything after the opening backtick is text until the next one, so the error covers the rest of the file.

```ts wrong
const name = `ada;
export { name };
```

```ts right
const name = `ada`;
export { name };
```
