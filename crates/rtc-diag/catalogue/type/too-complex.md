+++
severity = "error"
summary = "A type has too many members to write out."
help = "Use a wider type, such as `string`."
+++

Combining template literal types or crossing unions multiplies their members. The limit is one hundred thousand.

```ts wrong
type D = "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9";
type Code = `${D}${D}${D}${D}${D}${D}`;
export type { Code };
```

```ts right
type Code = string;
export type { Code };
```
