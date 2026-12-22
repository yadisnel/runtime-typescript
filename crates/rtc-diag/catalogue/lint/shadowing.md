+++
severity = "warning"
summary = "A name hides another of the same function."
help = "Give one of the two another name."
+++

Inside the block the name means the new value and outside it the old one. Whoever changes the code later can take one for the other. A function that is inside another has its own names, so a parameter called as a variable outside the function is fine.

```ts wrong
export function mean(list: number[]): number {
  const n = list.length;
  let sum = 0;
  for (const n of list) {
    sum += n;
  }
  return sum / n;
}
```

```ts right
export function mean(list: number[]): number {
  const count = list.length;
  let sum = 0;
  for (const n of list) {
    sum += n;
  }
  return sum / count;
}
```
