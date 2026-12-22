+++
severity = "error"
summary = "A word of the language is used as a name."
help = "Choose another name."
+++

Words such as `enum`, `class` or `return` have their own meaning. A property may have one of those names, as in `node.class`. A variable may not.

```ts wrong
let enum = 1;
```

```ts right
let kind = 1;
export { kind };
```
