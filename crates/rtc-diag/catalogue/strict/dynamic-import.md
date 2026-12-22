+++
severity = "error"
summary = "`import()` loads a module while the program runs."
help = "Use a static `import` at the top of the file."
+++

A server executable already holds all its modules, so there is nothing to load later. Static imports cost nothing at run time. In code that runs in the browser, `import()` with a literal path is allowed and splits the bundle.

```ts wrong
async function load(name: string): Promise<void> {
  await import(name);
}
export { load };
```

```ts right
import { helper } from "./helper";
export { helper };
// src/helper.ts
export const helper = 1;
```
