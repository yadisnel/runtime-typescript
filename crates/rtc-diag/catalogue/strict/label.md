+++
severity = "error"
summary = "`continue` names a label that is not on a loop."
help = "Put the label on the loop, or write the condition with `if`."
+++

`continue` starts the next turn of a loop, so the label it names has to be the loop's.

```ts wrong
for (const n of [1, 2, 3]) {
  check: {
    if (n === 2) {
      continue check;
    }
    console.log(n);
  }
}
```

```ts right
for (const n of [1, 2, 3]) {
  if (n === 2) {
    continue;
  }
  console.log(n);
}
```
