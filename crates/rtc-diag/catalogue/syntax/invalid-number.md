+++
severity = "error"
summary = "A number is written in a form the language does not have."
help = "Remove the leading zero, or write octal numbers with `0o`."
+++

Numbers with a leading zero, two dots or a letter glued to them are not valid. You can separate digits with a single `_`.

```ts wrong
const mask = 0x;
export { mask };
```

```ts right
const mask = 0xff;
export { mask };
```
