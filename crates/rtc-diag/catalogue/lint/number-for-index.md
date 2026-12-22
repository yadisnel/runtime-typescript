+++
severity = "warning"
summary = "A public function takes a position or a count as `number`."
help = "Give the parameter the type `i64`, or `i32` when it is always small."
+++

A `number` can be 1.5 or `NaN`, and neither is a position. An integer type tells whoever calls the function what fits, and the compiler keeps the value in an integer register.

```ts wrong
export function pick(list: string[], index: number): string | undefined {
  return list[index];
}
```

```ts right
export function pick(list: string[], wanted: string): string | undefined {
  return list.find((item) => item === wanted);
}
```
