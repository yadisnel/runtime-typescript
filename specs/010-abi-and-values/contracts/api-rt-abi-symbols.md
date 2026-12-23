# Contract: symbols of the C ABI of `rt-abi`

The entry points of [`rt-abi`](api-rt-abi.md) for values of type `symbol` (019).

### `rt_symbol_new`

```rust
extern "C-unwind" fn rt_symbol_new(description: *mut u8) -> *mut u8;
```

A new symbol of the heap. `description` is a string of the heap or of the program, or `undefined`.

### `rt_symbol_known`

```rust
extern "C" fn rt_symbol_known(which: u32) -> *mut u8;
```

The well-known symbol of that number: 0 is `Symbol.asyncDispose`, and the rest follow in alphabetical order. They are in
read-only memory.

### `rt_symbol_convert_fail`

```rust
extern "C-unwind" fn rt_symbol_convert_fail(is_number: u32);
```

Throws the `TypeError` with the code `ERR_SYMBOL_CONVERSION` of a symbol where a string is needed, or a number when
`is_number` is not 0.
