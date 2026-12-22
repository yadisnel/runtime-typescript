+++
severity = "error"
summary = "A cast claims a type that rt cannot check."
help = "Narrow the value with a guard."
+++

A cast to a subclass or to a member of a union compiles to a check that throws when the claim is false. For any other cast there is nothing to compare at run time, so a wrong claim would go unseen. A guard makes the check and gives you the type.

```ts wrong
const value: unknown = JSON.parse("3");
const n = value as number;
export { n };
```

```ts right
const value: unknown = JSON.parse("3");
const n = typeof value === "number" ? value : 0;
export { n };
```
