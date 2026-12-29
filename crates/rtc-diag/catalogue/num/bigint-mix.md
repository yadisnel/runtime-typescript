+++
severity = "error"
summary = "An operator joins a `bigint` and a number."
help = "Write both as `bigint`, or convert one of them with `BigInt()` or `Number()`."
+++

A `bigint` holds all the digits of an integer of any size. A `number` can have a fraction and keeps about 16 digits. An operator between them would lose part of one of the two values, so you say which type you want. You can still compare one with the other, as in `total < 2`.

```ts wrong
function double(total: bigint): bigint {
  return total * 2;
}
export { double };
```

```ts right
function double(total: bigint): bigint {
  return total * 2n;
}
export { double };
```
