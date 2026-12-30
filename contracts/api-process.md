# Contract: the process

The entry points of `rt-abi` for `rt:cli` and `rt:config` (FR-001 to FR-006), under the rules of the contract `api-rt-abi.md`
of 010. A `stream` is 0, 1 or 2: the standard input, output and error. What touches files or threads, or ends the process,
is done by the host that the runtime gives before the cores start (`rt_abi::process_entry::Host`).

### `rt_process_arguments`

```rust
extern "C-unwind" fn rt_process_arguments(region: u8) -> *mut u8;
```

An array with the arguments of the process, without the name of the program.

### `rt_process_variables`

```rust
extern "C-unwind" fn rt_process_variables(region: u8) -> *mut u8;
```

An array with the name and the value of each variable of the environment, one after the other. The environment is read
once, when the first core asks. A byte that is no UTF-8 is U+FFFD.

### `rt_process_folder`

```rust
extern "C-unwind" fn rt_process_folder(region: u8) -> *mut u8;
```

The folder of the executable; empty when the system does not say it.

### `rt_process_exit`

```rust
extern "C" fn rt_process_exit(code: i32);
```

Ends the process with this code, after the terminal shows again what is written. It does not return.

### `rt_terminal_is`

```rust
extern "C" fn rt_terminal_is(stream: i64) -> u8;
```

1 when the stream is a terminal, 0 when it is not.

### `rt_terminal_columns`

```rust
extern "C" fn rt_terminal_columns(stream: i64) -> i64;
```

The columns of the terminal; 0 when the stream is another thing or does not say it.

### `rt_terminal_write`

```rust
extern "C" fn rt_terminal_write(stream: i64, text: *mut u8);
```

Writes the text at once, to the standard error for the stream 2 and to the standard output for any other. A closed stream
loses it.

### `rt_terminal_wait`

```rust
extern "C" fn rt_terminal_wait(promise: *mut u8, is_hidden: u8);
```

Settles the promise, which is pending, in the heap and without a value, when the standard input has a line for it. The
prompts of a core are read one after the other, and the core is not idle while one waits. With `is_hidden` the terminal
does not show what is written.

### `rt_terminal_line`

```rust
extern "C-unwind" fn rt_terminal_line(region: u8) -> *mut u8;
```

The first line that no prompt has taken, with its end; empty at the end of the input.

### `rt_settings_read`

```rust
extern "C-unwind" fn rt_settings_read(path: *mut u8, reloads: i64, region: u8) -> *mut u8;
```

The settings file at a path: an empty text when there is no such file; `=` and its tables as JSON; or `!` and what is
wrong with it, a line `<line>:<column>: <problem>` for each problem. All the cores that ask with the same `reloads` get the
same answer (FR-004).

### `rt_settings_tell`

```rust
extern "C" fn rt_settings_tell(text: *mut u8, reloads: i64, code: i32);
```

Writes to the standard error what a person has to know of the settings read after `reloads` reloads, and ends the process
with `code` when it is not 0. Only the first core that calls it for the same `reloads` writes its text. The others that end
the process wait for its end, so what the first one writes is whole.

### `rt_reload_count`

```rust
extern "C" fn rt_reload_count() -> i64;
```

How many times this core has been told to reload its settings.

### `rt_reload_wait`

```rust
extern "C" fn rt_reload_wait(promise: *mut u8, seen: i64);
```

Settles the promise, which is pending, in the heap and without a value, at the next reload; at once when the count is no
longer `seen`. A core may end while a promise waits here.
