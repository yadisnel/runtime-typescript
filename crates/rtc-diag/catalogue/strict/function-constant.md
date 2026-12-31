+++
severity = "error"
summary = "The `length` or the `name` of a function that the program does not name is read, or a function goes where an object is asked for."
help = "Pass the number or the name beside the function."
+++

The declaration of a function tells its `length` and its `name`, so rt writes them where the program says which function it is: by its name, by a constant that holds it, or as a method of an object whose classes all write it with as many parameters. A parameter, a field or the element of a list may hold any function of its type, and a compiled function keeps neither of the two. For the same reason, a function does not go where an object with properties is asked for, as in `const o: { length: number } = handler`.

```ts wrong
function wants(handler: (a: number, b: number) => number): number {
  return handler.length;
}
console.log(wants((a, b) => a + b));
```

```ts right
const add = (a: number, b: number): number => a + b;
console.log(add.length);
```
