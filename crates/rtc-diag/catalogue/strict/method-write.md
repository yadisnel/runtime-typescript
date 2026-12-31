+++
severity = "error"
summary = "The program writes a method, or covers an inherited one with a field."
help = "Declare a field that holds the function, as in `close: () => void = …`, or write a subclass with the method."
+++

A method belongs to its class. The objects of the class have no place for another function, so nothing can take the place of a method in one of them. The same goes for the classes of the library: `promise.then = f` and `date.getTime = f` have nowhere to write.

A subclass changes a method with a method. A field with its name, `override close = () => {}`, would leave the calls of the superclass with the first one.

An object that gets its function later declares a field, whose type says what it takes.

```ts wrong
class Door {
  close(): string {
    return "closed";
  }
}
export const door = new Door();
door.close = () => "locked";
```

```ts right
class Door {
  close: () => string = () => "closed";
}
export const door = new Door();
door.close = () => "locked";
```
