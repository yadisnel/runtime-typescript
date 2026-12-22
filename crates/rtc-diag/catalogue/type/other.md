+++
severity = "error"
summary = "A type error the official compiler also reports, with its number."
help = "Follow the message; the number after it is the one the TypeScript documentation uses."
+++

rt gives its own code to the frequent errors. The rest keep the message of the official compiler, with its number, so you can look it up.

```ts wrong
class Point {
  x = 0;
}
class Point3 extends Point {
  constructor() {
    console.log("made");
  }
}
export { Point3 };
```

```ts right
class Point {
  x = 0;
}
class Point3 extends Point {
  constructor() {
    super();
    console.log("made");
  }
}
export { Point3 };
```
