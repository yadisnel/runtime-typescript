+++
severity = "warning"
summary = "`== null` asks for two values and only one is possible."
help = "Write `=== null` or `=== undefined`; `rt fix` writes the one the type has."
+++

`value == null` is true for `null` and for `undefined`. When the type of the value has only one of them, the exact comparison tells the reader which. When it has both, `== null` is right and the rule says nothing.

```ts wrong
export const known = (name: string | undefined): boolean => name != null;
```

```ts right
export const known = (name: string | undefined): boolean => name !== undefined;
```
