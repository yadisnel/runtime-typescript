+++
severity = "error"
summary = "A name is declared twice in the same place."
help = "Rename one of them or remove it."
+++

Two variables of a block, two members of a class or two default exports of a module cannot share a name.

```ts wrong
interface User {
  name: string;
  name: number;
}
export type { User };
```

```ts right
interface User {
  name: string;
  age: number;
}
export type { User };
```
