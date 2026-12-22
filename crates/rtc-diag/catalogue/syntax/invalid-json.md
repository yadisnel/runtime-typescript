+++
severity = "error"
summary = "An imported file is not valid JSON."
help = "Correct the file at the line the message gives."
+++

JSON has no comments and no trailing commas, its keys go between double quotes. rt also refuses a key that is repeated.

```ts wrong
// src/main.ts
import data from "./data.json" with { type: "json" };
export { data };
// src/data.json
{ "a": 1, }
```

```ts right
// src/main.ts
import data from "./data.json" with { type: "json" };
export { data };
// src/data.json
{ "a": 1 }
```
