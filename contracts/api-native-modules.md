# Contract: the native modules that compiled code names

Each crate `rt-std-*` with operations for the [calls](api-rt-abi-calls.md) exports one function with the C convention, which
gives the address of its `Module` as the `rt_call_new` of `rt-abi` takes it. It does not throw. The module of `std/` calls it,
so a program links only the crates of the modules that it imports.

### `rt_fs_module`

```rust
extern "C" fn rt_fs_module() -> i64;
```

The operations of `rt:fs` (031), in `rt-std-fs`.

### `rt_sql_module`

```rust
extern "C" fn rt_sql_module() -> i64;
```

The operations of `rt:sql` (036), in `rt-std-sql`.

### `rt_storage_module`

```rust
extern "C" fn rt_storage_module() -> i64;
```

The operations of `rt:storage` (051), in `rt-std-storage`.

### `rt_http_client_module`

```rust
extern "C" fn rt_http_client_module() -> i64;
```

The operations of the client of `rt:http` (034), in `rt-std-http`.

### `rt_mail_module`

```rust
extern "C" fn rt_mail_module() -> i64;
```

The operations of `rt:mail` (050), in `rt-std-mail`.

### `rt_nats_module`

```rust
extern "C" fn rt_nats_module() -> i64;
```

The operations of `rt:nats` (037), in `rt-std-nats`.

### `rt_social_module`

```rust
extern "C" fn rt_social_module() -> i64;
```

The operation of `ImageResponse` (068), in `rt-std-og`. It reads the pictures and the fonts of the image among the files of
the program.

### `rt_telemetry_module`

```rust
extern "C" fn rt_telemetry_module() -> i64;
```

The operations of `rt:trace` (053), in `rt-std-telemetry`.

### `rt_net_module`

```rust
extern "C" fn rt_net_module() -> i64;
```

The operations of `rt:net` (032), in `rt-std-net`.

### `rt_request_module`

```rust
extern "C" fn rt_request_module() -> i64;
```

The operations of a request that the server has given (033): its time limit, its work after the answer and its end, and the
numbers of the requests of a core for the metrics (053), in `rt-std-http`.

### `rt_redis_module`

```rust
extern "C" fn rt_redis_module() -> i64;
```

The operations of `rt:redis` (037), in `rt-std-redis`.

## Adding an operation

An operation that gives how many bytes a file has, in a crate `rt-std-example`:

1. In `crates/rt-std-example/src/calls.rs`, a number for the operation and its code. `start` gets the operations that wait
   and `now` those that never do; `stop` closes what the program left open when its core ends.

   ```rust
   pub static MODULE: Module = Module { start, now, stop };

   fn start(asked: Asked) {
       rt_runtime::calls::run(asked.id, serve(asked));
   }

   async fn serve(asked: Asked) -> Ended {
       let operation = asked.operation;
       let mut given = asked.arguments();
       match operation {
           0 => size_of(given.text()).await.map(|size| Answer::of_numbers(vec![size])),
           _ => Err(Answer::default()),
       }
   }
   ```

   `Err` is an operation that failed. Its answer has what the module needs for the error of the program: `rt:fs` gives the
   message, the code, the path and the system call. An `Answer` may have objects of the heap, so it is made on the core and
   not in the blocking pool.

2. In `std/example/`, the same number and the arguments in the same order. `Call` is in `std/lang/calls.ts`. The call ends
   on every path.

   ```ts
   const SIZE: i64 = 0;

   export async function sizeOf(path: string): Promise<i64> {
     const call = new Call(exampleModule(), SIZE).text(path);
     await call.start();
     const size = call.hasFailed ? -1 : call.numberAt(0);
     call.end();
     return size;
   }
   ```

A new module needs its function `rt_example_module` as well:

- in this contract and in a task of this specification;
- as `exampleModule(): i64` in `std/example/native.ts`, with its row in `crates/rtc-lower/src/runtime.rs` and in
  `crates/rtc-analysis/src/natives.rs`;
- defined in `crates/rt-start/src/lib.rs` for the executables, and in `external` of `crates/rtc-codegen-harness/src/lib.rs`
  for the tests of the compiler, which run without the engine: there `start` does its work at once and calls `finish`.
