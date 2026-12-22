+++
severity = "error"
summary = "A parameter, a field or a result has no type and none can be deduced."
help = "Write its type."
+++

The compiler deduces the type of a variable from its value. The type of a callback's parameter comes from the function that receives it. A parameter of a function you declare has to say its type.

```ts wrong
function double(n) {
  return 2;
}
export { double };
```

```ts right
function double(n: number): number {
  return n * 2;
}
export { double };
```
