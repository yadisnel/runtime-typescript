+++
severity = "error"
summary = "A type declares keys of any name."
help = "Use `HashMap<string, T>` from `rt:collections`."
+++

`{ [k: string]: T }` and `Record<string, T>` describe an object whose fields are not known. rt gives every object a fixed list of fields. A map holds entries whose keys are data. `Record` with a union of literals is fine, because it lists its fields.

```ts wrong
interface Totals {
  [name: string]: number;
}
export type { Totals };
```

```ts right
type Totals = Record<"apples" | "pears", number>;
export type { Totals };
```
