+++
severity = "error"
summary = "A `namespace` or `module` block groups declarations."
help = "Move the declarations to a file of their own and import it."
+++

A file is already a module with its own names. `import * as geometry from "./geometry"` gives the same way of writing `geometry.unit`.

```ts wrong
namespace Geometry {
  export const unit = 1;
}
export const size = Geometry.unit;
```

```ts right
import * as geometry from "./geometry";
export const size = geometry.unit;
// src/geometry.ts
export const unit = 1;
```
