+++
severity = "error"
summary = "A string has no closing quote."
help = "Close the string on its line, or use a template with backticks for several lines."
+++

A string between quotes ends on the line where it starts. To go on in the next line, close it and join the parts with `+`.

```ts wrong
const name = "ada;
export { name };
```

```ts right
const name = "ada";
export { name };
```
