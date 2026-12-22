+++
severity = "error"
summary = "A syntax error that is rare enough to have no code of its own."
help = "Follow the message."
+++

The parser describes the problem in its own words. The frequent errors have a code and a page of their own.

```ts wrong
function read(value: Promise<number>): number {
  return await value;
}
export { read };
```

```ts right
async function read(value: Promise<number>): Promise<number> {
  return await value;
}
export { read };
```
