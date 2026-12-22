+++
severity = "error"
summary = "A `for…in` loop goes over the names of the fields of an object."
help = "Use `for…of` over `Object.keys(value)`, or over a map."
+++

`for…in` also visits inherited names and gives each key as a plain `string`. `Object.keys` gives the object's own keys. With a map you go over its entries.

```ts wrong
const totals = { apples: 3, pears: 5 };
for (const key in totals) {
  console.log(key);
}
```

```ts right
const totals = { apples: 3, pears: 5 };
for (const key of Object.keys(totals)) {
  console.log(key);
}
```
