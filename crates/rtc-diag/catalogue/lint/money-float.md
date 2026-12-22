+++
severity = "error"
summary = "An amount of money is a `number`."
help = "Give it the type `decimal`, or count the cents in an integer."
+++

A `number` cannot hold 0.1: `0.1 + 0.2` is 0.30000000000000004. The cents that go missing appear in the invoice. The rule looks at each variable or field, and at each parameter, whose name ends in `price`, `amount`, `total`, `importe` or `precio`, when its type is written `number` or its first value has decimals.

```ts wrong
export interface Line {
  price: number;
}
```

```ts right
export interface Line {
  priceInCents: number;
}
```
