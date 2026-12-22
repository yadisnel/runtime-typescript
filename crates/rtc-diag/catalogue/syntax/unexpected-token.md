+++
severity = "error"
summary = "The code has a symbol or a word the grammar does not allow there."
help = "Look just before the marked place: a bracket, a comma or an operator is often missing."
+++

The parser reports the first token that cannot continue what came before, so the cause is usually a little earlier.

```ts wrong
const total = (1 + 2;
export { total };
```

```ts right
const total = (1 + 2);
export { total };
```
