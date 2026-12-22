+++
severity = "error"
summary = "A value is used where another type is expected."
help = "Change the value, or the declared type if the value is right."
+++

The message names the type of the value and the type that is expected. When both are objects, look for the field that is missing or has another type.

```ts wrong
const port: number = "8080";
export { port };
```

```ts right
const port: number = 8080;
export { port };
```
