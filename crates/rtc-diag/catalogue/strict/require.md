+++
severity = "error"
summary = "A module uses the CommonJS forms `require`, `import x = require()` or `export =`."
help = "Use `import` and `export`."
+++

rt links modules when it compiles and knows only ES modules. Replace `export =` with a default or a named export. Replace `require` with an `import` at the top of the file.

```ts wrong
const config = { name: "config" };
export = config;
```

```ts right
const config = { name: "config" };
export default config;
```
