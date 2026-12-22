+++
severity = "error"
summary = "`Proxy` and `Reflect` work on objects with no fixed shape."
help = "Use a class with accessors, composition, or a map."
+++

A proxy decides what a field read means while the program runs, so the compiler cannot place the field or call the right function. When you want to watch reads or writes, a class with `get` and `set` accessors does it for the fields you name.

```ts wrong
const target = { value: 1 };
const watched = new Proxy(target, {});
export { watched };
```

```ts right
class Watched {
  #value = 1;
  get value(): number {
    console.log("read");
    return this.#value;
  }
}
const watched = new Watched();
export { watched };
```
