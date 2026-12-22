+++
severity = "error"
summary = "`arguments` gives the parameters without their types."
help = "Use a rest parameter: `...values: T[]`."
+++

A rest parameter is a real array with a type. The signature of the function then shows that it takes any number of values.

```ts wrong
function count(): number {
  return arguments.length;
}
export { count };
```

```ts right
function count(...values: number[]): number {
  return values.length;
}
export { count };
```
