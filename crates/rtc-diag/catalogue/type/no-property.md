+++
severity = "error"
summary = "The type has no property with that name."
help = "Check the spelling, or declare the property in the type."
+++

When a property has a similar name, the message suggests it. A property that exists only in some members of a union can be read after a check that leaves those members.

```ts wrong
const user = { name: "ada" };
export const size = user.nmae;
```

```ts right
const user = { name: "ada" };
export const size = user.name;
```
