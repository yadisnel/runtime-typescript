+++
severity = "error"
summary = "An accessor of shared data changes a variable of its module."
help = "Keep the accessor free of changes, and keep the state in a variable of the module."
+++

A frozen object at the top of a module is stored once for all the cores of the server. If reading it changed a variable, each core would change a different one, because each has its own copy of the module's variables.

```ts wrong
let reads = 0;
const SETTINGS = Object.freeze({
  get theme(): string {
    reads++;
    return "dark";
  },
});
export { SETTINGS, reads };
```

```ts right
const SETTINGS = Object.freeze({
  get theme(): string {
    return "dark";
  },
});
export { SETTINGS };
```
