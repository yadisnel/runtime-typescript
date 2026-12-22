+++
severity = "warning"
summary = "An experimental module that is now stable is imported by its old name."
help = "Import the `rt:` name; `rt fix` writes it for you."
+++

When an experimental module becomes stable, its name changes from `rtx:` to `rt:`. The old name keeps working for one
major version and gives you the same module as the new one.

```ts
import { thing } from "rtx:thing";
```

```ts
import { thing } from "rt:thing";
```
