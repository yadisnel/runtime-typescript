+++
severity = "error"
summary = "The type of a key does not say when two keys are the same."
help = "Use a primitive, a tuple or an object type of them as the key, or give its class the methods of `Hashable`."
+++

A `HashMap` and a `HashSet` compare their keys by value. An array, a function, an object of a class without `hash` and `equals` and a type that contains itself have no such comparison.

```ts wrong
import { HashSet } from "rt:collections";

const seen = new HashSet<string[]>();
seen.add(["a", "b"]);
```

```ts right
import { HashSet } from "rt:collections";

const seen = new HashSet<[string, string]>();
seen.add(["a", "b"]);
```
