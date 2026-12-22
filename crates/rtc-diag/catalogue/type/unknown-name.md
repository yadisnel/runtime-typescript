+++
severity = "error"
summary = "No declaration or import has that name."
help = "Declare it, import it, or check the spelling."
+++

When a similar name is in reach, the message suggests it. The globals of Node.js, such as `process` and `Buffer`, do not exist in rt.

```ts wrong
const total = 1;
export const twice = totl * 2;
```

```ts right
const total = 1;
export const twice = total * 2;
```
