+++
severity = "error"
summary = "`concat` adds the elements of an array that is itself an element of the other."
help = "Write the array as one element: `[...lists, list]`."
+++

`concat` takes elements and arrays of elements. Of any array it gets, it adds the elements. With an array of arrays, `lists.concat(list)` passes the check of TypeScript because `list` is one element. The call then adds the numbers of `list` where only arrays belong. A type parameter without a constraint may stand for an array, so it has the same rule.

```ts wrong
export function added(lists: number[][], list: number[]): number[][] {
  return lists.concat(list);
}
```

```ts right
export function added(lists: number[][], list: number[]): number[][] {
  return [...lists, list];
}
```
