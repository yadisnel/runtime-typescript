+++
severity = "error"
summary = "An object is read or written with a key known only when the program runs."
help = "Use `HashMap<K, V>` from `rt:collections`, or give the key a union of literal types."
+++

The fields of an object have fixed places in memory, chosen when your program compiles. A key of type `string` could name any field or none. If the keys are data, such as names read from a request, the right structure is a map. If the keys are a few names you know, give the variable the type of those names and the read is allowed.

A key between brackets in an object literal has to name one property, for the same reason. To change one of a few known fields in a copy, make the copy first and write the field after: `const next = { ...form }; next[field] = value`.

```ts wrong
const prices = { apple: 3, pear: 5 };
function price(name: string): unknown {
  return prices[name];
}
export { price };
```

```ts right
const prices = { apple: 3, pear: 5 };
function price(name: "apple" | "pear"): number {
  return prices[name];
}
export { price };
```
