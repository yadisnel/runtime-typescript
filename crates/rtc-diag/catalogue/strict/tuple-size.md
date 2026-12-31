+++
severity = "error"
summary = "A tuple keeps the elements that its type says."
help = "Declare the value as an array, or make another one with `[...pair, value]`."
+++

The type of a tuple says how many elements it has, and rt lays it out with one field for each. TypeScript takes `pair.push(3)` because a tuple has the members of an array. `push`, `pop`, `shift`, `unshift` and `splice` would leave a tuple that its type does not describe. So would a write of `length`, and a write at an index that is any `number`. A write at an index that the type tells, as `pair[0] = 3`, changes no size. A tuple with optional elements or with a rest takes all of these.

```ts wrong
const pair: [number, number] = [1, 2];
pair.push(3);
console.log(pair.length);
```

```ts right
const pair: [number, number] = [1, 2];
const list = [...pair, 3];
console.log(list.length);
```
