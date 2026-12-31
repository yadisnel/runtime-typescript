+++
severity = "error"
summary = "An object literal has a generic method, or a generic function is read where nothing tells its types."
help = "Write a class with the method and make an object of it, or give a type to what holds the function, as in `const held: (value: number) => number = same`."
+++

rt compiles a generic function once for each list of types that the program calls it with. A method of a class has all of them. An object literal keeps a function in a field, which holds one, so its code cannot depend on the types of each call. The same goes for a literal given as an interface with a generic method, such as `Set`, `Crypto` or `ReadableStream`; a class that `implements` the interface takes its place.

A method whose type parameters are only the types of whole parameters, `has<S>(value: S): boolean`, takes any value and is accepted.

A generic function read without a call needs its types too. `values.map(same)` tells them, and so does `const held: (value: number) => number = same`. `const held = same` tells none, and neither does `const first = lists.first` of a class: write `(items: number[]) => lists.first(items)`.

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
