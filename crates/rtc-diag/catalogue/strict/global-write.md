+++
severity = "error"
summary = "A value is stored in `globalThis`."
help = "Declare a variable at the top of a module and export it."
+++

Global names are not declared anywhere, so nothing can check them. A variable of a module does the same work. The modules that need it import it. Each core of the server has its own copy.

```ts wrong
(globalThis as { counter?: number }).counter = 1;
```

```ts right
let counter = 1;
counter += 1;
export { counter };
```
