+++
severity = "error"
summary = "A comment tries to silence a rule or the checker."
help = "Remove the comment and fix what it hides."
+++

rt has no comment to turn a rule off. A comment of another tool has no effect here and tells the reader that something below is wrong. The rule knows the comments of TypeScript, ESLint, Biome, Deno, Prettier and the tools that measure coverage.

```ts wrong
// @ts-ignore
export const size = 1;
```

```ts right
export const size = 1;
```
