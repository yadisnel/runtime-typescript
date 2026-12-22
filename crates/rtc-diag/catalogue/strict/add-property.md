+++
severity = "error"
summary = "A field is added to an object whose type does not declare it."
help = "Declare the field in the object's type, optional if it is not always there."
+++

The object was created without a place for that field, so a cast cannot make one. Declare the type with every field it may have. Those that arrive later are optional.

```ts wrong
const point = { x: 1, y: 2 };
(point as { x: number; y: number; z?: number }).z = 3;
export { point };
```

```ts right
const point: { x: number; y: number; z?: number } = { x: 1, y: 2 };
point.z = 3;
export { point };
```
