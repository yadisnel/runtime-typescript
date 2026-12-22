+++
severity = "error"
summary = "A number with a fraction is given to an integer type."
help = "Write an integer, or declare a `number`."
+++

`i32`, `i64`, `u8`, `u32` and `u64` hold integers only. A price such as `9.5` needs a `number`, or an integer count of a smaller unit.

```ts wrong
const price: i32 = 9.5;
export { price };
```

```ts right
const price: number = 9.5;
export { price };
```
