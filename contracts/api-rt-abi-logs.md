# Contract: runtime functions of `rt:log`

The entry points that `std/log/` calls (038). The conventions, the `region` parameter and the errors of memory are those of
[the other runtime functions](api-rt-abi.md).

### `rt_log_write`

```rust
extern "C" fn rt_log_write(line: *mut u8);
```

Puts `line`, an entry with the end of its line, in the buffer of the core. Without room for it, it is dropped and counted.

### `rt_log_change`

```rust
extern "C" fn rt_log_change(options: *mut u8);
```

Changes on this core the entries that the runtime writes itself, such as the ones of the requests (033). `options` has lines
`name=value` with what `configureLog` was given: `format`, `level`, `redact` with all the names that are hidden, and
`sample` with the part of each level, from `trace` to `fatal`. The lists are separated by commas.

### `rt_log_dropped`

```rust
extern "C" fn rt_log_dropped() -> i64;
```

How many entries of the program were lost: those that found a full buffer and those that their output did not take.

### `rt_log_fatal`

```rust
extern "C" fn rt_log_fatal(line: *mut u8);
```

Writes `line` and every entry before it, those of the other cores included, and ends the process with the code 1.

### `rt_log_open`

```rust
extern "C-unwind" fn rt_log_open(output: *mut u8, is_file: u8, max_bytes: i64, keep: i32, region: u8) -> *mut u8;
```

Writes the entries of now and sends the next ones to the file `output` when `is_file` is not 0, and else to the standard
stream `stderr` or `stdout`. A file is replaced when it would pass `max_bytes`, if that is over 0, and `keep` of the old
ones stay. The string that it gives is the error of the system, empty when there is none. The place where they already go
is not opened again.

### `rt_program_setting`

```rust
extern "C-unwind" fn rt_program_setting(name: *mut u8, region: u8) -> *mut u8;
```

The value of the variable `name` of the environment or, when `name` has a point, that of this key of `rt.toml`: `log.level`.
The texts of a list are separated by commas. It is empty when nothing sets it.
