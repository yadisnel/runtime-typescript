# Contract: the core under a test

The entry points of `rt-abi` for `rt:test`, under the rules of `api-rt-abi.md`. They
change the core that calls them, and no other.

### `rt_test_seed`

```rust
extern "C" fn rt_test_seed(seed: i64);
```

Makes the numbers of `Math.random`, from the next one on, those of this seed.

The hashes of a program are made before its code runs, so they have another way: with the setting `test.seeded=true`, which
only `rt test` writes, `rt-start` takes the seed from the second argument of the process.

### `rt_test_clock_start`

```rust
extern "C" fn rt_test_clock_start(time: i64);
```

Stops the clock at a time in milliseconds since the epoch: `rt_date_now` gives it, and the timers that are set from now on
end when the clock is moved to their time. The timers that were set before follow the clock of the host.

### `rt_test_clock_stop`

```rust
extern "C" fn rt_test_clock_stop();
```

Gives the core its clock again. The timers of the stopped one never end.

### `rt_test_clock_step`

```rust
extern "C" fn rt_test_clock_step(limit: i64) -> u8;
```

Moves the stopped clock to the time of its first timer and ends that timer, when it is not after `limit`, and gives 1.
Without such a timer it moves the clock to `limit` and gives 0. The clock never goes back.

### `rt_test_clock_pending`

```rust
extern "C" fn rt_test_clock_pending() -> i64;
```

How many timers wait for the stopped clock.

### `rt_test_cover`

```rust
extern "C" fn rt_test_cover(number: i32);
```

Counts one more time for the place `number` of the program. A build with coverage calls it at the start of each statement,
each function and each way of a branch; no other build has the call.

### `rt_test_covered`

```rust
extern "C-unwind" fn rt_test_covered(region: u8) -> *mut u8;
```

The places that the core has gone through and how many times, as a string: `number:times` for each one, with a space between
two, in the order of the numbers.

### `rt_test_wait`

```rust
extern "C" fn rt_test_wait(promise: *mut u8, delay: i64);
```

Settles the promise, which is pending, in the heap and without a value, in `delay` milliseconds of the clock that nothing
stops, after every microtask that can run now.

### `rt_test_time`

```rust
extern "C" fn rt_test_time() -> i64;
```

The nanoseconds of a clock that never goes back and that nothing stops.

### `rt_test_timers`

```rust
extern "C-unwind" fn rt_test_timers(region: u8) -> *mut u8;
```

An array with the stack of each timer that was made since the last call and that nothing has cleared, in order, and clears
them. Those of `rt_timer_apart` are not among them. The core notes the stacks from the first call on.

## The questions

`rt test` listens at a port of the machine and gives each process its address and a word in `RT_TEST_SERVICE`, as
`127.0.0.1:4000/word`. A process opens a connection for each question and writes one line of JSON.

`word` and `database`, which is `true`, ask for the server of databases. The answer is a line with `address`, the URL of a
database of the server for who may make others, or with `error`. The server may not take connections yet.

For a browser the line has `word`, `engine`
(`chromium` or `firefox`), `headless`, `locale`, `colorScheme` and `javaScript`. The answer is another line, with `address`, the
WebSocket of the protocol of the browser, and `script`, the expression that `rt:test/browser` evaluates in the pages; or with
`error`. The browser runs while the connection is open. If it ends first, a last line has what it wrote in `log`.

The report of the process has two records for the pages, before the `end` of their test:

- `screenshot`, with `name`, `engine`, `ratio` and `image`, a PNG in base 64;
- `trace`, with the JSON of `Page.prototype.trace` in `trace`.
