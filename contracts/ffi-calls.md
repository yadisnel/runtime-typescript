# Contract: the calls between compiled code and a crate

`rt::export` writes a shim for each function: a symbol of the C ABI that compiled code calls without anything between.
The crates that the attribute uses are `rt-export` and `rt-native`, which an author sees as `rt`.

## Shims

The symbol of the function `f` of the crate `c` is `rt_ffi_<c>_<f>`, with `_` for each `-` of the name of the crate.

| Type | Parameters of the shim | Result |
| --- | --- | --- |
| a number | itself | itself |
| `bool` | `u8`, 0 or 1 | `u8`, 0 or 1 |
| `&str`, `String` | the string | a string |
| bytes | the array of `u8`, the place of the first byte and how many there are, both `i64` | an array of `u8` |
| any other | the same three, for the bytes of the value as below | an array of `u8` with those bytes |

A shim that gives a string or an array has one more parameter, `region: u8`, the region of the program where it goes. The
shim of a function that is `async` or `blocking` gives an `i64`, the number of its job.

A value that is copied has its parts one after another, with the least significant byte first. An option is a byte, 0 or
1, and the value if there is one. A list, a text and some bytes are a `u32` with how many elements they have, and the
elements. A struct is its fields in their order. An enum is the number of the variant in a `u32`, and its fields.

## Records

While a crate is compiled with `RT_EXPORT_DIR` set, the attribute writes what it exports to `<crate>-<hash>.records` in
that folder, where the hash is FNV-1a of 64 bits, in hexadecimal, of the folder of its manifest. The first line is `(records 1)`; the number grows with every change of this contract, and `rt check` refuses
another one with `ffi::abi-mismatch`. Each of the other lines is a function, a struct or an enum:

```text
(fn thumbnail (params (png bytes) (width u32)) (result bytes) blocking fails (doc "The first bytes."))
(struct Size (fields (width u32) (height u32)))
(enum Shape (variants (unit Empty) (fields Circle (radius f64)) (value Box (named Size))))
```

The types are the names of the numbers, `bool`, `text`, `bytes`, `bytes-mut`, `unit`, `(option T)`, `(list T)` and
`(named N)`. After its result, a function says `blocking`, `async`, `fails` if it gives a `Result`, and `nocapture`.

## Functions of the runtime

The shims and `rt:ffi`, the module that the generated ones import, call these. All of them are in `rt-abi`.

### `rt_ffi_text`

```rust
extern "C-unwind" fn rt_ffi_text(start: *const u8, length: usize, region: u8) -> *mut u8;
```

A string with a copy of `length` bytes of UTF-8.

### `rt_ffi_bytes`

```rust
extern "C-unwind" fn rt_ffi_bytes(start: *const u8, length: usize, region: u8) -> *mut u8;
```

An array of `u8` with a copy of `length` bytes.

### `rt_ffi_throw`

```rust
extern "C-unwind" fn rt_ffi_throw(message: *const u8, length: usize, code: *const u8, code_length: usize) -> !;
```

Throws an `Error` with copies of the two texts. The shim calls it once the function of the crate has returned or its
panic has been caught.

### `rt_ffi_start`

```rust
extern "C" fn rt_ffi_start(data: *mut c_void, table: *const Table) -> i64;
```

Takes a job, and gives its number on this core. A `Table` has four functions of the C ABI: `run`, which does the work of
a `blocking` function; `poll`, which goes on with an `async` one and says whether it ended; `outcome`, which gives the
bytes of the value, or the message and the code of the error; and `drop`. One of the first two is null.

### `rt_ffi_wait`

```rust
extern "C" fn rt_ffi_wait(promise: *mut u8, id: i64);
```

Begins the job, `run` on a thread of the pool and `poll` on this core, and settles `promise` when it ends.

### `rt_ffi_finish`

```rust
extern "C-unwind" fn rt_ffi_finish(id: i64, region: u8) -> *mut u8;
```

Frees a job that ended, and gives an array of `u8` with the bytes that it left or throws its error. A job that the pool
refused throws `ERR_NATIVE`.

## The module of a crate

`rt check` writes `.rt/types/crate/<name>.ts`, which is what `crate:<name>` resolves to, and
`.rt/types/crate/<name>/native.ts`, with the declarations of the shims. The first one has the types of the crate and a
function for each of its own, which passes the arguments as above. A name of the crate that TypeScript keeps for itself,
as `new` or `delete`, is exported as it is.
