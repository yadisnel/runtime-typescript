+++
severity = "error"
summary = "Something that is not a function is called."
help = "Call a function, or remove the parentheses."
+++

A common cause is calling a property that is a value, such as `text.length()`.

```ts wrong
export const size = "text".length();
```

```ts right
export const size = "text".length;
```
