+++
severity = "error"
summary = "The value may be `undefined`."
help = "Check it with `if`, give a default with `??`, or read it with `?.`."
+++

Optional fields, optional parameters and array elements may hold no value. rt asks you to say what happens then.

```ts wrong
function size(name?: string): number {
  return name.length;
}
export { size };
```

```ts right
function size(name?: string): number {
  return name?.length ?? 0;
}
export { size };
```
