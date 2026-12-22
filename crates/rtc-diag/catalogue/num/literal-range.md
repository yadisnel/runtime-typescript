+++
severity = "error"
summary = "A number is out of the range of its integer type."
help = "Write a number the type holds, or declare a wider type."
+++

Each integer type holds a fixed range: `u8` from 0 to 255, `i32` from -2147483648 to 2147483647, `u32` from 0 to 4294967295. A number you write for one of them must be in its range.

```ts wrong
const port: u8 = 8080;
export { port };
```

```ts right
const port: u32 = 8080;
export { port };
```
