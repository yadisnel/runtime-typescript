+++
severity = "error"
summary = "The value may be `null`."
help = "Check it with `if`, give a default with `??`, or read it with `?.`."
+++

The type says `null` is one of its values. After a check such as `if (value !== null)`, the value has the rest of the type.

```ts wrong
function size(name: string | null): number {
  return name.length;
}
export { size };
```

```ts right
function size(name: string | null): number {
  return name === null ? 0 : name.length;
}
export { size };
```
