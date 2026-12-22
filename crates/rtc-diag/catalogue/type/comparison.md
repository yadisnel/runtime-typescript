+++
severity = "error"
summary = "Two values that can never be equal are compared."
help = "Check which value you meant to compare."
+++

The types have no value in common, so the result is always the same. It is often a misspelled literal.

```ts wrong
function open(state: "open" | "closed"): boolean {
  return state === "opened";
}
export { open };
```

```ts right
function open(state: "open" | "closed"): boolean {
  return state === "open";
}
export { open };
```
