+++
severity = "error"
summary = "An array is created with positions that hold nothing."
help = "Use `Array.from({ length: n }, make)` or `new Array<T>(n).fill(value)`."
+++

Every element of an array in rt has a value of the array's type. `new Array(3)` and `[1, , 3]` would leave positions with none. Say what each position holds when you create the array.

```ts wrong
const slots: number[] = new Array(3);
export { slots };
```

```ts right
const slots = Array.from({ length: 3 }, () => 0);
export { slots };
```
