+++
severity = "error"
summary = "An operator joins two numbers that no type holds together."
help = "Convert one of them to the type of the other with its function of `rt:num`."
+++

An operator needs a type that holds the values of both sides. There is one for `i32` and `i64`, which is `i64`. There is none for `i64` and `u64`, or for `i64` and `number`.

```ts wrong
function add(total: i64, extra: u64) {
  return total + extra;
}
export { add };
```

```ts right
function add(total: i64, extra: u32) {
  return total + extra;
}
export { add };
```
