+++
severity = "warning"
summary = "A regular expression can take an exponential time to fail."
help = "Leave a single way to read each text: join the nested repetitions into one, or make the alternatives start with different characters."
+++

When a repetition can read the same text in two ways, the engine tries every mix of them before it gives up. Each character more doubles the work. With a few dozen characters written on purpose, the match reaches its limit of steps and throws `ERR_REGEX_STEPS`.

```ts wrong
export function isList(text: string): boolean {
  return /^(\d+,?)+$/.test(text);
}
```

```ts right
export function isList(text: string): boolean {
  return /^\d+(?:,\d+)*,?$/.test(text);
}
```
