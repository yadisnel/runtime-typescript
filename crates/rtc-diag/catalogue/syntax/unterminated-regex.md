+++
severity = "error"
summary = "A regular expression has no closing `/`."
help = "Close it on its line, and write `\\/` for a slash inside it."
+++

A regular expression literal ends on the line where it starts. For a long one, join shorter strings and pass them to `new RegExp`.

```ts wrong
const digits = /[0-9]+;
export { digits };
```

```ts right
const digits = /[0-9]+/;
export { digits };
```
