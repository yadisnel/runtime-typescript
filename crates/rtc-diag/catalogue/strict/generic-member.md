+++
severity = "error"
summary = "An object literal has a generic method."
help = "Write a class with the method, which can implement the interface, and make an object of it."
+++

rt compiles a generic function once for each list of types that the program calls it with. A method of a class has all of them. An object literal keeps a function in a field, which holds one, so its code cannot depend on the types of each call. The same goes for a literal given as an interface with a generic method, such as `Set`, `Crypto` or `ReadableStream`; a class that `implements` the interface takes its place.

A method whose type parameters are only the types of whole parameters, `has<S>(value: S): boolean`, takes any value and is accepted.

```ts wrong
export const lists = {
  first<T>(items: T[]): T | undefined {
    return items[0];
  },
};
```

```ts right
class Lists {
  first<T>(items: T[]): T | undefined {
    return items[0];
  }
}
export const lists = new Lists();
```
