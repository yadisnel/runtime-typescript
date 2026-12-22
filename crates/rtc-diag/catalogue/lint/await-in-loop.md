+++
severity = "warning"
summary = "A loop waits for each item before it starts the next."
help = "Start them together and wait for all: `await Promise.all(items.map(…))`."
+++

Ten requests of 50 ms take half a second one after another. Sent together they take 50 ms. The rule looks at `for…of` loops and at `for` loops with a counter. It says nothing when a turn needs the one before: the loop leaves early, or changes a variable declared outside it.

```ts wrong
export async function load(ids: number[], get: (id: number) => Promise<void>): Promise<void> {
  for (const id of ids) {
    await get(id);
  }
}
```

```ts right
export async function load(ids: number[], get: (id: number) => Promise<void>): Promise<void> {
  await Promise.all(ids.map((id) => get(id)));
}
```
