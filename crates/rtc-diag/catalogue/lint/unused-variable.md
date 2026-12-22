+++
severity = "error"
summary = "A name is declared and never read."
help = "Remove it, or start its name with `_` if it has to stay."
+++

A name that nobody reads is often a mistake: a value that was computed and forgotten, or the wrong name used below. The rule looks at every name that the module declares and does not export, types included. It also looks at parameters. A parameter before one that is read has to stay, so the rule leaves it alone. The same goes for a field taken out of an object next to a `...rest`.

```ts wrong
function area(width: number, height: number): number {
  const half = width / 2;
  return width * height;
}
export { area };
```

```ts right
function area(width: number, height: number): number {
  return width * height;
}
export { area };
```
