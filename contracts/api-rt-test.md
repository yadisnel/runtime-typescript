# Contract: `rt:test`, `rt test` and `rt bench`

Exports of `rt:test` and the commands.

### `test`

```ts
function test(name: string, f: (t: TestContext) => void | Promise<void>, options?: { timeout?: Duration; retries?: i32; tags?: string[] }): void;
```

Registers a test. The tests of a file run one after another in one process, and the files run at once in several. `timeout`
is 5 s unless it says another one, and covers the test and each of its hooks apart. A test that fails is run `retries`
times more, and only the last time counts. Calling it while a test runs throws.

### `describe`

```ts
function describe(name: string, f: () => void): void;
```

Registers the tests that `f` registers in a group. The name of a test is that of its groups and its own, joined by ` > `.

### `beforeAll`

```ts
function beforeAll(f: () => void | Promise<void>): void;
```

Runs `f` before the first test of its group, or of the file. When it throws, no test of the group runs and the run fails.

### `afterAll`

```ts
function afterAll(f: () => void | Promise<void>): void;
```

Runs `f` after the last test of its group, also when one fails or another `afterAll` throws.

### `beforeEach`

```ts
function beforeEach(f: (t: TestContext) => void | Promise<void>): void;
```

Runs `f` before each test of its group and of those inside it, the outer ones first. A test whose `beforeEach` throws fails
without running.

### `afterEach`

```ts
function afterEach(f: (t: TestContext) => void | Promise<void>): void;
```

Runs `f` after each test of its group and of those inside it, the inner ones first, also when the test fails or another
`afterEach` throws.

### `expect`

```ts
function expect<T>(value: T): Expectation<T>;
```

Matchers: `toBe`, `toEqual` (structural, typed), `toStrictEqual`, `toBeNull`, `toBeUndefined`, `toBeDefined`, `toBeTruthy`,
`toBeFalsy`, `toBeGreaterThan`, `toBeGreaterThanOrEqual`, `toBeLessThan`, `toBeLessThanOrEqual`, `toBeCloseTo`, `toContain`,
`toHaveLength`, `toMatch`, `toMatchObject`, `toThrow`, `toThrowCode`, `rejects`, `resolves`, `not`, `toMatchSnapshot`. One
that does not hold throws an `ExpectationError`, whose code is `ERR_EXPECTATION` and whose message has the lines of the two
values that differ. `resolves` has `toBe`, `toEqual`, `toStrictEqual`, `toMatchObject`, `toBeUndefined` and `toBeDefined`, and
`rejects` has `toThrow` and `toThrowCode`; theirs give a promise. `toHaveLength` of a value without a length, `toContain` of
one that is no text, list or set, `toMatch` of one that is no text and the comparisons of one that is no number throw also with
`not`. A `Vec`, a `Deque` and a `BinaryHeap` are lists here, and `Bytes` has a length.

### `Expectation.prototype.toEqual`

```ts
toEqual(expected: T): void;
```

The two values have the same inside: primitives as `Object.is` compares them, arrays, `Vec` and `Deque` by their elements,
`BTreeMap` by its entries, `Map` and `HashMap` by their entries and `Set`, `HashSet` and `BinaryHeap` by their items in any
order, dates by their time, buffers, their views, blobs, `Bytes` and `BytesMut` by their bytes, `Headers` and `FormData` by
their entries, errors by their name, message and code, and other objects by their fields. A field that is `undefined` is as
one that is missing; `toStrictEqual` tells them apart. The fields of a class whose name begins with `#` are not seen: a test
asks for what the class shows of them.

### `Expectation.prototype.toThrowCode`

```ts
toThrowCode(this: Expectation<() => unknown>, code: string): void;
```

Calls the function and checks the `code` of the error that it throws. The compiler refuses it, and `toThrow`, for a value
that is not a function without parameters.

### `Expectation.prototype.toMatchSnapshot`

```ts
toMatchSnapshot(name?: string): void;
```

The text of the value is the one that `__snapshots__/<file>.snap`, next to the test, has under the name of the test and
`name`, or the place of the call among those without a name. Two snapshots of a file with the same name and another text
fail the test of the second one. A text is itself, and any other value is printed as a failure prints it. `rt test` writes a
snapshot that the file does not have and says so. `rt test -u` writes the ones that differ, and removes those that no test
takes when the whole file runs and every test passes: one that fails may not have come to its own.

### `TestContext.prototype.skip`

```ts
skip(reason: string): never;
```

Forbidden by the common rules: calling it fails the test with `ERR_TEST_SKIP` (no test is skipped); it exists only to give that clear error.

### `mockClock`

```ts
function mockClock(start?: Timestamp): MockClock;
```

Stops the clock of the test, at `start` or at the time that it is: `Date`, the clocks and the timers set from now on.
They go on when the test ends. A second call in one test throws. The waits of `rt:timer` end at their nanosecond, and
the timers of `setTimeout` at their millisecond.

- `advance(d: Duration): Promise<void>` moves it forward, and ends each timer on the way at its time.
- `set(t: Timestamp): Promise<void>` puts it at a time. It throws a `RangeError` when it goes back while timers wait.
- `runAll(): Promise<void>` ends every timer, also those that the others set. It throws after 100,000 of them.

They give a promise because what waits for a timer runs before the next one ends: the test awaits them.

### `mockFetch`

```ts
function mockFetch(routes: HashMap<string, (req: Request) => Response | Promise<Response>>): MockFetch;
```

Answers the requests of `fetch` and of the clients in place of their servers, until the test ends. No connection
is opened. Redirects, cookies, attempts, times and signals go on as with a server, but not the outbound policy, which is
for connections. A second call in one test throws, unless `restore()` came before.

The key of a route is a whole URL, where `*` is any text, also with `/`. A method in capital letters and a space before it
leave out the other methods: `POST https://example.com/users/*`. The query of the request counts only when the pattern has
a `?`. Of several routes that match, the one with the most text besides `*` answers, and between two with the same, the
one with a method. A route that gives `Response.error()` is a server that cuts the connection (`ECONNRESET`).

A request without a route throws, and the test fails though the program catches the error.

- `calls` has the requests in the order that they came, each attempt and each redirect too, with their bodies to read.
- `restore()` lets the requests go to their servers again.

An `EventSource` that connects during that time throws, because an answer of a route is no stream.

### `mockFn`

```ts
function mockFn<A extends unknown[], R>(impl?: (...a: A) => R): MockFn<A, R>;
```

Makes a function that notes its calls: `fn` is the function, `calls` has the arguments of each call, `returns` what each
call that did not throw gave, and `mockImplementation(impl)` changes what the next ones run. A call of a `fn` without an
implementation throws.

### `testServer`

```ts
function testServer(options?: { routes?: string; env?: HashMap<string, string>; database?: "memory" | "docker" }): Promise<TestServer>;
```

Opens the application of the project in the process of the test, without a socket: the route files of
`src/routes/`, or the default export of `src/main.ts`. One server is open at a time; what is wrong with its use is an
`Error` with the code `ERR_TEST_SERVER`.

- `routes` is the folder of the route files that answer, from that of the project, such as `src/routes/api`. The others
  answer 404, inside their middleware.
- `env` has variables that `rt:config` reads besides those of the process until the server closes. A module that reads one
  when it is initialized has read it before.
- `database` opens a database for `sql` and runs the migrations of `migrations/` in it: `"memory"`, one of SQLite in
  memory, and `"docker"`, an empty one in the server that `rt test` starts with the image of `[test] database`, such as
  `"postgres:18"`. The program `docker` runs its container, which is one for all the files of tests and ends with them.

The hooks of `onStart` run before the promise is fulfilled. `rt test` adds the application to the program of the tests when
one of the test files names `testServer`.

What the tests do stays in their program: `rt test` leaves out `cache.backend`, `cache.cdn_purge`, `jobs.leader`,
`observability.errors.endpoint` and `telemetry.otlp_endpoint` of `rt.toml`, so no test purges a CDN or reports the
errors that it causes. The variables `OTEL_EXPORTER_OTLP_*` of the process count as always.

A server that a test leaves open closes when the test ends, also when the test fails or takes too long, so it does not spoil
the next one. When what `onStop` runs has not ended 4 s later, the test fails with `ERR_TEST_SERVER`, and the environment and
the database are as before all the same. The server of a `beforeAll` is open until its `close`.

### `TestServer.prototype.fetch`

```ts
fetch(path: string, init?: RequestInit): Promise<Response>;
```

The answer of the application to a request, which goes through the router, the middleware and the server functions. `path`
is relative to `http://localhost`, and a whole URL is for the routes of its host. An error of the application is the
answer that a client gets, and one of the server goes to the standard error too. A redirect is the answer as it is.
The files that the program serves under `/_a/` are answered as the server does, by the rules of
[`api-assets.md`](api-assets.md).
A page has the style sheets and the modules of its islands at the addresses that they have in the server.
The rules of `[routing]`, `[[redirects]]` and `[[rewrites]]` go before the routes, as in the server: with a `base_path`,
the paths of a test have it, and a path outside gets a `404`. A rewrite to another server sends it the request, whose
body the test gives whole.
What the server adds by itself is not there: its security headers, the compression, the files of `public/` and the
paths of the health of the process. The `url` of a server function is the one that it has in the executable. When the test
cancels the body of an answer that comes in parts, `ctx.signal` is aborted, as it is when a client leaves.

### `TestServer.prototype.close`

```ts
close(): Promise<void>;
```

Waits for the requests that have no answer yet, such as one whose browser has gone to another page, for the parts of the
pages that nobody has read, for what the requests left with `waitUntil` and for the runs of the tasks. Then it runs the hooks of
`onStop`, closes the database and puts back the environment. All that it waits for has 3 s:
`ctx.signal` is aborted in the requests that are late, and the server closes without them. Another call gives the same promise,
and a `fetch` after it fails.

- An answer that nobody has read whole, such as one with events, ends: its `ctx.signal` is aborted, its source is cancelled
  and who reads it gets the end. The server does not wait for a source that stays in the middle of an `await`.
- A run of a task of the core that fails is not tried again: the error of its last attempt goes to the standard error, and the
  test does not fail for it. A run with a `delay` starts then. The next server has the attempts and the delays of each task.
- A task with a shared queue takes no more runs until something is added to it again.

### `bench`

```ts
function bench(name: string, f: (b: Bencher) => void | Promise<void>, options?: { warmup?: Duration; time?: Duration }): void;
```

Registers a benchmark. `b.iter(f: () => unknown): Promise<void>` measures `f`, and the benchmark awaits it: it calls `f`
for `warmup` (0.5 s), chooses how many calls each sample has, and takes 100 samples in about `time` (2 s). What the benchmark
does outside `iter` is not measured.

### `rt test`

```ts
rt test [paths…] [--filter <re>] [--tags <t>] [--seed <n>] [--release] [-u] [--coverage] [--watch] [--json] [--cores <n>]
```

Runs the files of `tests/` and the `*.test.ts` of `src/`, or those of the paths. They are compiled to one executable, as
production code is, and each file runs in a process of its own, `--cores` at once. It prints a line for each
file, what failed with its stack and what the test wrote, and the seed; it exits with 1 on failure, and also when no test
runs. `--filter` is a regular expression on the name of the test with those of its groups, and `--tags` a list joined by
commas. `--seed` repeats the order of the tests and the numbers of `Math.random` of another run. A process that ends in a test,
or that is silent for 5 s more than its test may take, fails that test. `--json` prints one JSON value: `seed` and `files`,
each with `path`, `tests` (`name`, `passed`, `ms`, `problems`, `output`) and `others`, what failed outside a test. `--coverage`
writes `lcov.info` and pages from `index.html` in `.rt/coverage/`, and prints the percentages of each file of `src/` that is
no test: the lines where a statement starts, the functions, and the ways of the branches. The ways are both sides of `if` and
of `? :`, the one of an `if` without `else` too, each `case` of a `switch` and what it does when none fits, each operand of
a chain of `&&`, `||` and `??`, and each value by default. With `--json` the percentages go to the standard error.

### `rt bench`

```ts
rt bench [paths…] [--filter <re>] [--save <name>] [--compare <name>] [--json]
```

Runs the benchmarks of the `*.bench.ts` files in a release build, one file after another, each in a process with one core
that does not change. It prints the mean, the median, the 99th percentile, the standard deviation and the outliers of each
one, and how it changes from the last run or from the one that `--compare` names, when Welch's t-test tells the change from
chance at 95 %. `.rt/bench/` keeps the last run and those of `--save`.
