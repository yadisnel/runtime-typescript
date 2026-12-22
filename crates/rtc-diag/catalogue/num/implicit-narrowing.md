+++
severity = "error"
summary = "A number is given to a type that does not hold all its values."
help = "Convert it with the function of `rt:num` that has the name of the type, which checks the value."
+++

rt converts a number on its own only when no value is lost: an `i32` fits an `i64` and a `number`. A `number` may have a fraction, and an `i64` has digits that a `number` cannot hold, so you say how to convert them.

```ts wrong
function half(size: number): i32 {
  return size / 2;
}
export { half };
```

```ts right
function half(size: number): number {
  return size / 2;
}
export { half };
```
