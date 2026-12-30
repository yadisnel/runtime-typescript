+++
severity = "error"
summary = "A value of another module is read before that module has run."
help = "Break the cycle, or read the value inside a function."
+++

The modules import each other. One of them reads, at its top level, a value the other has not computed yet, so the read would always fail.

```ts wrong
// src/main.ts
import { a } from "./a";
console.log(a);
// src/a.ts
import { b } from "./b";
export const a: number = b + 1;
// src/b.ts
import { a } from "./a";
export const b: number = a + 1;
```

```ts right
// src/main.ts
import { a } from "./a";
console.log(a);
// src/a.ts
import { b } from "./b";
export const a = b + 1;
// src/b.ts
export const b = 1;
```
