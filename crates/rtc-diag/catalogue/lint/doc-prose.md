+++
severity = "warning"
summary = "The comment of a declaration has words that say nothing."
help = "Say what the declaration does and what it gives, with plain words."
+++

The comment of an exported declaration is its page in the documentation. Words such as `seamless` or `it is worth noting` take the place of a fact. The rule looks at the comments that start with `/**` for the signs of the prose rules.

```ts wrong
/** A seamless way to add numbers. */
export const add = (a: number, b: number): number => a + b;
```

```ts right
/** The sum of two numbers. */
export const add = (a: number, b: number): number => a + b;
```
