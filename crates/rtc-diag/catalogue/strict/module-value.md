+++
severity = "error"
summary = "A module is not a value when the program runs."
help = "Read each member from the name of the module, as `shapes.area`, or put the ones you need in an object."
+++

`import * as shapes` gives a name to read the exports of a module from. The compiler finds each one where the program names it, and no object holds them all. The name cannot be an argument, take part in a destructuring or go in another object.

```ts wrong
import * as shapes from "./shapes";
const { area } = shapes;
console.log(area);
// src/shapes.ts
export const area = 3;
```

```ts right
import * as shapes from "./shapes";
const area = shapes.area;
console.log(area);
// src/shapes.ts
export const area = 3;
```
