+++
severity = "error"
summary = "A type is defined as itself."
help = "Put the reference inside an object or an array."
+++

The name of a type cannot be the whole of its own definition. Inside a field it can, which is how you write trees and lists.

```ts wrong
type Tree = Tree | number;
export type { Tree };
```

```ts right
type Tree = { left: Tree; right: Tree } | number;
export type { Tree };
```
