+++
severity = "error"
summary = "A decorator uses the form from before the standard."
help = "Use a standard decorator on a class or on one of its members."
+++

Parameter decorators and `experimentalDecorators` belong to a TypeScript proposal that the language standard replaced. rt implements the standard ones, which decorate a class or one of its members.

```ts wrong
function inject(_target: object, _key: string | symbol | undefined, _index: number): void {}
class Service {
  constructor(@inject readonly name: string) {}
}
export { Service };
```

```ts right
class Service {
  constructor(readonly name: string) {}
}
export { Service };
```
