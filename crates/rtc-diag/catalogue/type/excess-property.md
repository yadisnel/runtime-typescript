+++
severity = "error"
summary = "An object literal has a property its type does not declare."
help = "Remove the property, or declare it in the type."
+++

This is often a misspelled optional field, which would otherwise go unseen. The check applies to literals, whose fields you write on the spot.

```ts wrong
interface Options {
  port?: number;
}
const options: Options = { prot: 80 };
export { options };
```

```ts right
interface Options {
  port?: number;
}
const options: Options = { port: 80 };
export { options };
```
