+++
severity = "error"
summary = "A test is skipped, or the others are."
help = "Fix the test, or remove it if it has no use."
+++

A skipped test is green in the report and checks nothing. With `only` the same happens to all the others of the file. If the test belongs to one system, put it in a file that runs only there.

```ts wrong
// src/main.test.ts
import { test } from "rt:test";
test.skip("adds", () => undefined);
```

```ts right
// src/main.test.ts
import { test } from "rt:test";
test("adds", () => undefined);
```
