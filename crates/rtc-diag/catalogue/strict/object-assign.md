+++
severity = "error"
summary = "`Object.assign` copies fields onto an object that already exists."
help = "Build a new object with a spread: `{ ...a, ...b }`."
+++

`Object.assign` may add fields the target's type does not declare. A spread makes a new object. Its type has the fields of both.

```ts wrong
const defaults = { port: 80, host: "localhost" };
Object.assign(defaults, { port: 8080 });
export { defaults };
```

```ts right
const defaults = { port: 80, host: "localhost" };
const options = { ...defaults, port: 8080 };
export { options };
```
