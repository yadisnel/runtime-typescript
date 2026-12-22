# Contract: `rt:test`, `rt test` and `rt bench`

Exports of `rt:test` and the commands.

### `test`

```ts
function test(name: string, f: (t: TestContext) => void | Promise<void>, options?: { timeout?: Duration; retries?: i32; tags?: string[] }): void;
```

Registers a test; tests of a file run on one core in order, files run in parallel across cores.

### `describe`

```ts
function describe(name: string, f: () => void): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `beforeAll`

```ts
function beforeAll(f: () => void | Promise<void>): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `afterAll`

```ts
function afterAll(f: () => void | Promise<void>): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `beforeEach`

```ts
function beforeEach(f: (t: TestContext) => void | Promise<void>): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `afterEach`

```ts
function afterEach(f: (t: TestContext) => void | Promise<void>): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `expect`

```ts
function expect<T>(value: T): Expectation<T>;
```

Matchers: `toBe`, `toEqual` (structural, typed), `toStrictEqual`, `toBeNull`, `toBeUndefined`, `toBeDefined`, `toBeTruthy`, `toBeFalsy`, `toBeGreaterThan`, `toBeGreaterThanOrEqual`, `toBeLessThan`, `toBeLessThanOrEqual`, `toBeCloseTo`, `toContain`, `toHaveLength`, `toMatch`, `toMatchObject`, `toThrow`, `toThrowCode`, `rejects`, `resolves`, `not`, `toMatchSnapshot`; failures print a typed diff.

### `Expectation.prototype.toEqual`

```ts
toEqual(expected: T): void;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Expectation.prototype.toThrowCode`

```ts
toThrowCode(code: string): void;
```

Checks the `code` of the thrown error.

### `Expectation.prototype.toMatchSnapshot`

```ts
toMatchSnapshot(name?: string): void;
```

Snapshots in `__snapshots__/` next to the test; `rt test -u` updates them.

### `TestContext.prototype.skip`

```ts
skip(reason: string): never;
```

Forbidden by the common rules: calling it fails the test with `ERR_TEST_SKIP` (no test is skipped); it exists only to give that clear error.

### `mockClock`

```ts
function mockClock(start?: Timestamp): MockClock;
```

Replaces the `clock` of 028 and the timers of 030 for the current test: `advance(d)`, `set(t)`, `runAll()`.

### `mockFetch`

```ts
function mockFetch(routes: HashMap<string, (req: Request) => Response | Promise<Response>>): MockFetch;
```

Intercepts `fetch` and the HTTP client by URL pattern; unmatched requests fail the test.

### `mockFn`

```ts
function mockFn<A extends unknown[], R>(impl?: (...a: A) => R): MockFn<A, R>;
```

Records calls; `calls`, `returns`, `mockImplementation`.

### `testServer`

```ts
function testServer(options?: { routes?: string; env?: HashMap<string, string>; database?: "memory" | "docker" }): Promise<TestServer>;
```

Starts the project's application in process without opening ports (section 13.2); `TestServer.fetch(path, init)` sends requests through the real router and middleware.

### `TestServer.prototype.fetch`

```ts
fetch(path: string, init?: RequestInit): Promise<Response>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `TestServer.prototype.close`

```ts
close(): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `bench`

```ts
function bench(name: string, f: (b: Bencher) => void | Promise<void>, options?: { warmup?: Duration; time?: Duration }): void;
```

Statistics: mean, median, p99, standard deviation, outliers; compared with the previous run stored in `.rt/bench/`.

### `rt test`

```ts
rt test [paths…] [--filter <re>] [--tags <t>] [--seed <n>] [--release] [-u] [--coverage] [--watch] [--json] [--cores <n>]
```

Compiles tests as production code (section 13.2), runs them in parallel across cores, prints results, exits 1 on failure; `--coverage` writes LCOV and an HTML report for TypeScript lines and branches; `--seed` fixes `Math.random`, hash seeds and test order.

### `rt bench`

```ts
rt bench [paths…] [--filter <re>] [--save <name>] [--compare <name>] [--json]
```

Runs benchmarks in a release build with pinned cores, prints statistics and the change from the previous or named run, with significance by Welch's t-test.
