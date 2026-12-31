+++
severity = "warning"
summary = "An object without a `toString` is turned into a text."
help = "Read the field you want, call the method that writes the value, or declare `toString`."
+++

The text of an object that declares no `toString` is `[object Object]`, whatever the object holds. It gives no error where it is made: the program goes on and fails later, when something reads the text. The rule looks at `value.toString()`, `String(value)`, `${value}` and the sum of a text and a value.

```ts wrong
interface Point {
  x: number;
  y: number;
}
export function shown(point: Point): string {
  return `at ${point}`;
}
```

```ts right
interface Point {
  x: number;
  y: number;
}
export function shown(point: Point): string {
  return `at ${point.x}, ${point.y}`;
}
```
