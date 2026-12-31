+++
severity = "error"
summary = "An array that can be written does not take a tuple."
help = "Give a new array, as `[...pair]`, or ask for a `readonly` array."
+++

rt lays out a tuple with one field for each element, and an array in another way. Where a `readonly number[]` is asked for, a tuple gives a copy. A copy is no use where the array can be written, because the writes would not reach the tuple. The rule also finds the tuple inside another type: a list of tuples given as a `number[][]`, or a property.

```ts wrong
function sum(numbers: number[]): number {
  return numbers.reduce((total, one) => total + one, 0);
}
const pair: [number, number] = [1, 2];
console.log(sum(pair));
```

```ts right
function sum(numbers: readonly number[]): number {
  return numbers.reduce((total, one) => total + one, 0);
}
const pair: [number, number] = [1, 2];
console.log(sum(pair));
```
