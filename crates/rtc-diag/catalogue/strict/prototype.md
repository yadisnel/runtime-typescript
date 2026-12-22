+++
severity = "error"
summary = "The prototype of an object is read or changed."
help = "Use composition or a subclass."
+++

The methods of a class are fixed when it compiles. Changing `__proto__`, calling `Object.setPrototypeOf` or `Object.defineProperty`, or assigning to `X.prototype` would change them for objects that already exist. Hold the other object in a field and call it, or extend the class.

```ts wrong
const parent = { greet: (): string => "hello" };
const child = {};
Object.setPrototypeOf(child, parent);
export { child };
```

```ts right
const parent = { greet: (): string => "hello" };
const child = { parent };
console.log(child.parent.greet());
export { child };
```
