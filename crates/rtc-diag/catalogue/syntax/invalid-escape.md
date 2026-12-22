+++
severity = "error"
summary = "A string has an escape sequence that does not exist or is cut short."
help = "Write `\\xHH`, `\\uHHHH` or `\\u{H…}`, or `\\\\` for a backslash."
+++

`\x` takes two hexadecimal digits and `\u` four, or any number between braces up to 10FFFF.

```ts wrong
const text = "\x4";
export { text };
```

```ts right
const text = "\x41";
export { text };
```
