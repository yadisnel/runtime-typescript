+++
severity = "error"
summary = "A `catch` does nothing with the error."
help = "Handle the error, write it in the log, or let it go up by removing the `try`."
+++

An error that disappears turns into a strange result far from its cause. If the failure is expected, write in the `catch` what happens then: give another value, or keep the error to tell it later. A block that has only a comment is empty for this rule.

```ts wrong
export function read(text: string): unknown {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {}
  return value;
}
```

```ts right
export function read(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}
```
