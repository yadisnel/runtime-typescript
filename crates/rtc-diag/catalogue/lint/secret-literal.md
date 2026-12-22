+++
severity = "error"
summary = "The code holds what looks like a secret."
help = "Read it from the configuration or from the environment, and change the secret: it is already in the history."
+++

Everybody who can read the repository can read the secret, and it stays in the history after you remove the line. The rule looks at texts that look random and have a name with `key`, `secret`, `token` or `password` in it.

```ts wrong
export const apiKey = "q8Zr2LxV7mTn4KpW9sYd";
```

```ts right
export function connect(apiKey: string): string {
  return `Bearer ${apiKey}`;
}
```
