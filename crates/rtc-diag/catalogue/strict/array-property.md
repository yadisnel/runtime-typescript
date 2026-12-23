+++
severity = "error"
summary = "An interface that extends an array type adds a property to it."
help = "Declare an object type with the array in one field and the other properties beside it."
+++

An array has its elements and no other property, so no value of this type could be made without a cast. An interface that only gives a name to an array type, `interface Row extends Array<string> {}`, is that array type.

```ts wrong
interface Row extends Array<string> {
  title: string;
}
export function show(row: Row): string {
  return `${row.title}: ${row.join()}`;
}
```

```ts right
interface Row {
  title: string;
  cells: string[];
}
export function show(row: Row): string {
  return `${row.title}: ${row.cells.join()}`;
}
```
