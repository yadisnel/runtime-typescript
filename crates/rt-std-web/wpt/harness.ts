// The functions of `resources/testharness.js` of the Web Platform Tests, and of the scripts that `PROVIDED` of
// `crates/xtask/src/wpt.rs` lists, with types, for the tests that `cargo xtask wpt` rewrites.

export class AssertionError extends Error {
  override name = "AssertionError";
}

function fail(expected: string, message: string | undefined): never {
  throw new AssertionError(message === undefined ? expected : `${message}: ${expected}`);
}

function shown(value: unknown): string {
  if (typeof value === "string") return JSON.stringify(value);
  if (Object.is(value, -0)) return "-0";
  if (typeof value === "bigint") return `${value}n`;
  if (typeof value === "number" || typeof value === "boolean") return `${value}`;
  if (value instanceof Error) return `${value.name}: ${value.message}`;
  return value === undefined ? "undefined" : value === null ? "null" : typeof value;
}

/** A variable that the test gives a value to later. */
export function later<T>(): T | undefined {
  return undefined;
}

export function assert_equals(actual: unknown, expected: unknown, message?: string): void {
  if (!Object.is(actual, expected)) fail(`${shown(actual)} is not ${shown(expected)}`, message);
}

export function assert_not_equals(actual: unknown, unexpected: unknown, message?: string): void {
  if (Object.is(actual, unexpected)) fail(`it is ${shown(unexpected)}`, message);
}

export function assert_true(actual: unknown, message?: string): void {
  if (actual !== true) fail(`${shown(actual)} is not true`, message);
}

export function assert_false(actual: unknown, message?: string): void {
  if (actual !== false) fail(`${shown(actual)} is not false`, message);
}

export function assert_in_array(actual: unknown, expected: readonly unknown[], message?: string): void {
  if (!expected.some((value) => Object.is(value, actual))) fail(`${shown(actual)} is not one of the values`, message);
}

export function assert_array_equals(
  actual: ArrayLike<unknown>,
  expected: ArrayLike<unknown>,
  message?: string,
): void {
  if (actual.length !== expected.length) fail(`${actual.length} elements, not ${expected.length}`, message);
  for (let at = 0; at < expected.length; at++) {
    if (!Object.is(actual[at], expected[at])) {
      fail(`element ${at}: ${shown(actual[at])} is not ${shown(expected[at])}`, message);
    }
  }
}

export function assert_typed_array_equals(actual: ArrayBufferView, expected: ArrayBufferView, message?: string): void {
  assert_equals(actual.byteOffset, expected.byteOffset, message);
  assert_equals(actual.byteLength, expected.byteLength, message);
  assert_equals(actual.buffer.byteLength, expected.buffer.byteLength, message);
  assert_array_equals(new Uint8Array(actual.buffer), new Uint8Array(expected.buffer), message);
}

export function assert_equals_typed_array(actual: ArrayBufferView, expected: ArrayBufferView): void {
  const bytes = (view: ArrayBufferView): Uint8Array =>
    new Uint8Array(view.buffer, view.byteOffset, view.byteLength);
  assert_array_equals(bytes(actual), bytes(expected));
}

/** What `read()` of a reader and `next()` of an iterator give. */
interface Read {
  readonly done?: boolean | undefined;
  readonly value?: unknown;
}

function same_values(actual: unknown, expected: unknown): boolean {
  if (actual instanceof Uint8Array && expected instanceof Uint8Array) {
    return actual.length === expected.length && actual.every((byte, at) => byte === expected[at]);
  }
  return Object.is(actual, expected);
}

export function assert_object_equals(actual: Read, expected: Read, message?: string): void {
  if (actual.done !== expected.done) fail(`done is ${shown(actual.done)}`, message);
  if (!same_values(actual.value, expected.value)) {
    fail(`${shown(actual.value)} is not ${shown(expected.value)}`, message);
  }
}

export function assert_iter_result(actual: Read, value: unknown, done: boolean, message?: string): void {
  assert_equals(actual.value, value, message);
  assert_equals(actual.done, done, message);
}

export function assert_less_than(actual: number, bound: number, message?: string): void {
  if (!(actual < bound)) fail(`${actual} is not less than ${bound}`, message);
}

export function assert_greater_than(actual: number, bound: number, message?: string): void {
  if (!(actual > bound)) fail(`${actual} is not greater than ${bound}`, message);
}

export function assert_less_than_equal(actual: number, bound: number, message?: string): void {
  if (!(actual <= bound)) fail(`${actual} is greater than ${bound}`, message);
}

export function assert_greater_than_equal(actual: number, bound: number, message?: string): void {
  if (!(actual >= bound)) fail(`${actual} is less than ${bound}`, message);
}

export function assert_approx_equals(actual: number, expected: number, epsilon: number, message?: string): void {
  if (!(Math.abs(actual - expected) <= epsilon)) fail(`${actual} is not near ${expected}`, message);
}

export function assert_regexp_match(actual: string, expected: RegExp, message?: string): void {
  if (!expected.test(actual)) fail(`${shown(actual)} does not match`, message);
}

export function assert_unreached(message?: string): never {
  fail("this should not be reached", message);
}

/** The names that `assert_throws_dom` takes for the older constants. */
const NAMES_OF_CODES = new Map([
  ["INDEX_SIZE_ERR", "IndexSizeError"],
  ["INVALID_CHARACTER_ERR", "InvalidCharacterError"],
  ["INVALID_STATE_ERR", "InvalidStateError"],
  ["NOT_SUPPORTED_ERR", "NotSupportedError"],
  ["SYNTAX_ERR", "SyntaxError"],
  ["DATA_CLONE_ERR", "DataCloneError"],
]);

function check_js(name: string, error: unknown, message: string | undefined): void {
  if (!(error instanceof Error) || error.name !== name) fail(`expected a ${name}, not ${shown(error)}`, message);
}

function check_dom(name: string, error: unknown, message: string | undefined): void {
  const expected = NAMES_OF_CODES.get(name) ?? name;
  if (!(error instanceof DOMException) || error.name !== expected) {
    fail(`expected the DOMException ${expected}, not ${shown(error)}`, message);
  }
}

function check_exactly(expected: unknown, error: unknown, message: string | undefined): void {
  if (!Object.is(error, expected)) fail(`${shown(error)} is not the error expected`, message);
}

function thrown(run: () => unknown, message: string | undefined): unknown {
  try {
    run();
  } catch (error) {
    return error;
  }
  return fail("it did not throw", message);
}

async function rejected(promise: PromiseLike<unknown>, message: string | undefined): Promise<unknown> {
  try {
    await promise;
  } catch (error) {
    return error;
  }
  return fail("it did not reject", message);
}

export function assert_throws_js(name: string, run: () => unknown, message?: string): void {
  check_js(name, thrown(run, message), message);
}

export function assert_throws_dom(name: string, run: () => unknown, message?: string): void {
  check_dom(name, thrown(run, message), message);
}

export function assert_throws_exactly(expected: unknown, run: () => unknown, message?: string): void {
  check_exactly(expected, thrown(run, message), message);
}

export async function promise_rejects_js(
  _test: Test,
  name: string,
  promise: PromiseLike<unknown>,
  message?: string,
): Promise<void> {
  check_js(name, await rejected(promise, message), message);
}

export async function promise_rejects_dom(
  _test: Test,
  name: string,
  promise: PromiseLike<unknown>,
  message?: string,
): Promise<void> {
  check_dom(name, await rejected(promise, message), message);
}

export async function promise_rejects_exactly(
  _test: Test,
  expected: unknown,
  promise: PromiseLike<unknown>,
  message?: string,
): Promise<void> {
  check_exactly(expected, await rejected(promise, message), message);
}

export function step_timeout(run: () => void, ms: number): void {
  setTimeout(run, ms);
}

export function delay(ms: number): Promise<void> {
  return new Promise<void>((resolve) => {
    setTimeout(() => {
      resolve();
    }, ms);
  });
}

export async function flushAsyncEvents(): Promise<void> {
  for (let turn = 0; turn < 4; turn++) await delay(0);
}

/** What a test gets to define its steps. */
export class Test {
  private readonly ended = Promise.withResolvers<void>();
  private readonly cleanups: (() => unknown)[] = [];

  /** Runs a step: what it throws fails the test. */
  step(run: () => unknown): void {
    try {
      run();
    } catch (error) {
      this.ended.reject(error);
    }
  }

  step_func<A extends readonly unknown[]>(run: (...args: A) => unknown): (...args: A) => void {
    return (...args) => {
      this.step(() => run(...args));
    };
  }

  step_func_done<A extends readonly unknown[]>(run: (...args: A) => unknown): (...args: A) => void {
    return (...args) => {
      this.step(() => run(...args));
      this.done();
    };
  }

  unreached_func(message?: string): () => void {
    return () => {
      this.step(() => assert_unreached(message));
    };
  }

  step_timeout(run: () => void, ms: number): void {
    setTimeout(() => {
      this.step(run);
    }, ms);
  }

  add_cleanup(run: () => unknown): void {
    this.cleanups.push(run);
  }

  done(): void {
    this.ended.resolve();
  }

  /** Waits for `done()` or for a step that fails. */
  wait(): Promise<void> {
    return this.ended.promise;
  }

  async clean(): Promise<void> {
    for (const run of this.cleanups) await run();
  }
}

const failures: string[] = [];
const waiting: (() => Promise<void>)[] = [];

function failed(name: string, error: unknown): void {
  failures.push(`${name}: ${shown(error)}`);
}

export function test(run: (t: Test) => unknown, name = "untitled"): void {
  const own = new Test();
  try {
    run(own);
  } catch (error) {
    failed(name, error);
  }
  waiting.push(() => own.clean());
}

export function async_test(run: (t: Test) => unknown, name = "untitled"): void {
  const own = new Test();
  own.step(() => run(own));
  waiting.push(async () => {
    try {
      await own.wait();
    } catch (error) {
      failed(name, error);
    }
    await own.clean();
  });
}

export function promise_test(run: (t: Test) => PromiseLike<unknown>, name = "untitled"): void {
  waiting.push(async () => {
    const own = new Test();
    try {
      await Promise.race([run(own), own.wait()]);
    } catch (error) {
      failed(name, error);
    }
    await own.clean();
  });
}

/** Runs the tests that wait, one after the other, and fails with what the tests did not pass. */
export async function finished(): Promise<void> {
  for (const run of waiting) await run();
  if (failures.length > 0) throw new AssertionError(failures.join("\n"));
}

/** What `test_blob` and `test_blob_binary` of `FileAPI/support/Blob.js` expect. */
interface Expected<T> {
  readonly expected: T;
  readonly type: string;
  readonly desc: string;
}

export function test_blob(make: () => Blob, { expected, type, desc }: Expected<string>): void {
  promise_test(async () => {
    const blob = make();
    assert_false(blob instanceof File);
    assert_equals(blob.type, type);
    assert_equals(blob.size, expected.length);
    assert_equals(await blob.text(), expected);
  }, desc);
}

export function test_blob_binary(make: () => Blob, { expected, type, desc }: Expected<readonly number[]>): void {
  promise_test(async () => {
    const blob = make();
    assert_false(blob instanceof File);
    assert_equals(blob.type, type);
    assert_equals(blob.size, expected.length);
    assert_array_equals(new Uint8Array(await blob.arrayBuffer()), expected);
  }, desc);
}

export function createBuffer(type: "ArrayBuffer", length: number, options?: { maxByteLength?: number }): ArrayBuffer {
  assert_equals(type, "ArrayBuffer");
  return options === undefined ? new ArrayBuffer(length) : new ArrayBuffer(length, options);
}

export async function readableStreamToArray<T>(
  stream: ReadableStream<T>,
  reader: ReadableStreamDefaultReader<T> = stream.getReader(),
): Promise<T[]> {
  const chunks: T[] = [];
  for (;;) {
    const step = await reader.read();
    if (step.done) return chunks;
    chunks.push(step.value);
  }
}

export async function concatenateStream(stream: ReadableStream<Uint8Array>): Promise<Uint8Array> {
  const chunks = await readableStreamToArray(stream);
  const whole = new Uint8Array(chunks.reduce((size, chunk) => size + chunk.byteLength, 0));
  let offset = 0;
  for (const chunk of chunks) {
    whole.set(chunk, offset);
    offset += chunk.byteLength;
  }
  return whole;
}

/** A readable stream that keeps in `events` what was asked of its source. */
class RecordingReadableStream extends ReadableStream<unknown> {
  private readonly controllers: readonly ReadableStreamDefaultController<unknown>[];
  readonly events: unknown[];
  readonly eventsWithoutPulls: unknown[];

  constructor(
    source: UnderlyingDefaultSource<unknown>,
    strategy: QueuingStrategy<unknown> | undefined,
    controllers: readonly ReadableStreamDefaultController<unknown>[],
    events: unknown[],
    eventsWithoutPulls: unknown[],
  ) {
    super(source, strategy);
    this.controllers = controllers;
    this.events = events;
    this.eventsWithoutPulls = eventsWithoutPulls;
  }

  get controller(): ReadableStreamDefaultController<unknown> {
    return this.controllers[0] ?? assert_unreached("the stream has not started");
  }
}

export function recordingReadableStream(
  extras: UnderlyingDefaultSource<unknown> = {},
  strategy?: QueuingStrategy<unknown>,
): RecordingReadableStream {
  const controllers: ReadableStreamDefaultController<unknown>[] = [];
  const events: unknown[] = [];
  const eventsWithoutPulls: unknown[] = [];
  const source: UnderlyingDefaultSource<unknown> = {
    start(controller) {
      controllers.push(controller);
      return extras.start?.(controller);
    },
    pull(controller) {
      events.push("pull");
      return extras.pull?.(controller);
    },
    cancel(reason) {
      events.push("cancel", reason);
      eventsWithoutPulls.push("cancel", reason);
      return extras.cancel?.(reason);
    },
  };
  return new RecordingReadableStream(source, strategy, controllers, events, eventsWithoutPulls);
}

/** A writable stream that keeps in `events` what was asked of its sink. */
class RecordingWritableStream extends WritableStream<unknown> {
  private readonly controllers: readonly WritableStreamDefaultController[];
  readonly events: unknown[];

  constructor(
    sink: UnderlyingSink<unknown>,
    strategy: QueuingStrategy<unknown> | undefined,
    controllers: readonly WritableStreamDefaultController[],
    events: unknown[],
  ) {
    super(sink, strategy);
    this.controllers = controllers;
    this.events = events;
  }

  get controller(): WritableStreamDefaultController {
    return this.controllers[0] ?? assert_unreached("the stream has not started");
  }
}

export function recordingWritableStream(
  extras: UnderlyingSink<unknown> = {},
  strategy?: QueuingStrategy<unknown>,
): RecordingWritableStream {
  const controllers: WritableStreamDefaultController[] = [];
  const events: unknown[] = [];
  const sink: UnderlyingSink<unknown> = {
    start(controller) {
      controllers.push(controller);
      return extras.start?.(controller);
    },
    write(chunk, controller) {
      events.push("write", chunk);
      return extras.write?.(chunk, controller);
    },
    close() {
      events.push("close");
      return extras.close?.();
    },
    abort(reason) {
      events.push("abort", reason);
      return extras.abort?.(reason);
    },
  };
  return new RecordingWritableStream(sink, strategy, controllers, events);
}

/** A transform stream that keeps in `events` what was asked of its transformer. */
class RecordingTransformStream extends TransformStream<unknown, unknown> {
  private readonly controllers: readonly TransformStreamDefaultController<unknown>[];
  readonly events: unknown[];

  constructor(
    transformer: Transformer<unknown, unknown>,
    writable: QueuingStrategy<unknown> | undefined,
    readable: QueuingStrategy<unknown> | undefined,
    controllers: readonly TransformStreamDefaultController<unknown>[],
    events: unknown[],
  ) {
    super(transformer, writable, readable);
    this.controllers = controllers;
    this.events = events;
  }

  get controller(): TransformStreamDefaultController<unknown> {
    return this.controllers[0] ?? assert_unreached("the stream has not started");
  }
}

export function recordingTransformStream(
  extras: Transformer<unknown, unknown> = {},
  writable?: QueuingStrategy<unknown>,
  readable?: QueuingStrategy<unknown>,
): RecordingTransformStream {
  const controllers: TransformStreamDefaultController<unknown>[] = [];
  const events: unknown[] = [];
  const transformer: Transformer<unknown, unknown> = {
    start(controller) {
      controllers.push(controller);
      return extras.start?.(controller);
    },
    transform(chunk, controller) {
      events.push("transform", chunk);
      if (extras.transform !== undefined) return extras.transform(chunk, controller);
      controller.enqueue(chunk);
      return undefined;
    },
    flush(controller) {
      events.push("flush");
      return extras.flush?.(controller);
    },
  };
  return new RecordingTransformStream(transformer, writable, readable, controllers, events);
}
