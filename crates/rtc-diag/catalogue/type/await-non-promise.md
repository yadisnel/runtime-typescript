+++
severity = "error"
summary = "`await` is used in a function that is not `async`, or a promise is used as a condition."
help = "Mark the function `async`, or wait for the promise before you test it."
+++

A promise is an object, so `if (promise)` is always true. Write `if (await promise)`.

```ts wrong
async function ready(): Promise<boolean> {
  return true;
}
async function run(): Promise<number> {
  if (ready()) {
    return 1;
  }
  return 0;
}
export { run };
```

```ts right
async function ready(): Promise<boolean> {
  return true;
}
async function run(): Promise<number> {
  if (await ready()) {
    return 1;
  }
  return 0;
}
export { run };
```
