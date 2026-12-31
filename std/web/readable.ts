// `ReadableStream` and its readers, as the Streams standard says. A stream of bytes is one whose source says
// `type: "bytes"`: its controller is in `readable_bytes.ts`, and that of the others in `readable_default.ts`.
import { stepsOf } from "../lang/array_async.ts";
import { checkView, type View } from "../lang/array_buffer.ts";
import { fulfilPromise, pendingPromise, rejectPromise, retyped } from "../lang/native.ts";
import { Uint8Array } from "../lang/typed_arrays.ts";
import type { AbortSignal } from "./abort.ts";
import { Pipe } from "./pipe.ts";
import {
  type ByteSource,
  type ByteStream,
  type FillRequest,
  ReadableByteStreamController,
} from "./readable_bytes.ts";
import type { ControlledStream, ReadableController, ReadRequest } from "./readable_controller.ts";
import { type DefaultSource, ReadableStreamDefaultController } from "./readable_default.ts";
import {
  endsWell,
  fulfilled,
  highWaterMarkOf,
  invalidState,
  Line,
  type QueuingStrategy,
  quiet,
  rejected,
  silence,
} from "./stream_parts.ts";
import { teeBytes, teeChunks } from "./tee.ts";
import type { WritableStream } from "./writable.ts";

const READABLE = 0;
const CLOSED = 1;
const ERRORED = 2;

const BYTES = "bytes";

/** What the program gives to make a stream: one of chunks or one of bytes. */
export interface UnderlyingSource<R> {
  autoAllocateChunkSize?: number;
  cancel?: (reason?: unknown) => void | PromiseLike<void>;
  pull?: (controller: ReadableStreamDefaultController<R> | ReadableByteStreamController) =>
    | void
    | PromiseLike<void>;
  start?: (
    controller: ReadableStreamDefaultController<R> | ReadableByteStreamController,
  ) => unknown;
  type?: "bytes";
}

/** What `pipeTo` does with one stream when the other ends or fails. */
export interface StreamPipeOptions {
  preventAbort?: boolean;
  preventCancel?: boolean;
  preventClose?: boolean;
  signal?: AbortSignal;
}

/** The two ends of a transformation, which `pipeThrough` takes. */
export interface ReadableWritablePair<R, W> {
  readable: ReadableStream<R>;
  writable: WritableStream<W>;
}

/** Whether a stream goes on after the loop that reads it ends. */
export interface ReadableStreamIteratorOptions {
  preventCancel?: boolean;
}

/** What a reader gives: a chunk, or the end. */
export type ReadResult<T> = { done: false; value: T } | { done: true; value: T | undefined };

/**
 * Data that you read by parts, as they come.
 * @example
 * ```ts
 * const numbers = new ReadableStream<number>({
 *   start(controller) {
 *     controller.enqueue(1);
 *     controller.enqueue(2);
 *     controller.close();
 *   },
 * });
 * for await (const number of numbers) {
 *   console.log(number);
 * }
 * ```
 */
export class ReadableStream<R = unknown> implements ControlledStream<R> {
  #state = READABLE;
  #error: unknown = undefined;
  #isDisturbed = false;
  #controller: ReadableController<R> | undefined = undefined;
  #reader: ReadableStreamDefaultReader<R> | undefined = undefined;
  #byobReader: ReadableStreamBYOBReader | undefined = undefined;
  readonly #requests: Line<ReadRequest<R>> = new Line();
  readonly #fills: Line<FillRequest> = new Line();
  readonly #isOfBytes: boolean;

  constructor(underlyingSource?: UnderlyingSource<R> | null, strategy?: QueuingStrategy<R>) {
    const source = underlyingSource ?? {};
    this.#isOfBytes = source.type === BYTES;
    if (this.#isOfBytes) {
      if (strategy?.size !== undefined) {
        const error = new RangeError("A stream of bytes has no `size` in its strategy");
        error.code = "ERR_INVALID_ARG_VALUE";
        throw error;
      }
      const stream = retyped<ReadableStream<R>, ByteStream>(this);
      const byteSource = retyped<UnderlyingSource<R>, ByteSource>(source);
      const bytesAhead = highWaterMarkOf(strategy?.highWaterMark, 0);
      const ofBytes = new ReadableByteStreamController(stream, byteSource, bytesAhead);
      this.#controller = retyped<ReadableByteStreamController, ReadableController<R>>(ofBytes);
      ofBytes.start$();
      return;
    }
    const given = retyped<UnderlyingSource<R>, DefaultSource<R>>(source);
    const mark = highWaterMarkOf(strategy?.highWaterMark, 1);
    const controller = new ReadableStreamDefaultController(this, given, mark, strategy?.size);
    this.#controller = controller;
    controller.start$();
  }

  get [Symbol.toStringTag](): string {
    return "ReadableStream";
  }

  static from<R>(iterable: Iterable<R> | AsyncIterable<R>): ReadableStream<R> {
    return streamOf(iterable);
  }

  get locked(): boolean {
    return this.#reader !== undefined || this.#byobReader !== undefined;
  }

  cancel(reason?: Error): Promise<void> {
    return this.locked
      ? rejected(invalidState("The stream is locked to a reader"))
      : this.cancel$(reason);
  }

  getReader(options?: { mode?: "byob" }):
    | ReadableStreamDefaultReader<R>
    | ReadableStreamBYOBReader {
    if (options?.mode === undefined) {
      return new ReadableStreamDefaultReader<R>(this);
    }
    return new ReadableStreamBYOBReader(
      retyped<ReadableStream<R>, ReadableStream<Uint8Array>>(this),
    );
  }

  pipeThrough<T>(
    transform: ReadableWritablePair<T, R>,
    options?: StreamPipeOptions,
  ): ReadableStream<T> {
    if (this.locked) {
      throw invalidState("The stream is locked to a reader");
    }
    if (transform.writable.locked) {
      throw invalidState("The stream to write is locked to a writer");
    }
    silence(this.#pipe(transform.writable, options));
    return transform.readable;
  }

  pipeTo(destination: WritableStream<R>, options?: StreamPipeOptions): Promise<void> {
    if (this.locked) {
      return rejected(invalidState("The stream is locked to a reader"));
    }
    if (destination.locked) {
      return rejected(invalidState("The stream to write is locked to a writer"));
    }
    return this.#pipe(destination, options);
  }

  tee(): [ReadableStream<R>, ReadableStream<R>] {
    if (this.#isOfBytes) {
      const parts = teeBytes(retyped<ReadableStream<R>, ReadableStream<Uint8Array>>(this));
      return retyped<
        [ReadableStream<Uint8Array>, ReadableStream<Uint8Array>],
        [ReadableStream<R>, ReadableStream<R>]
      >(parts);
    }
    return teeChunks(this);
  }

  values(options?: ReadableStreamIteratorOptions): ReadableStreamAsyncIterator<R> {
    const reader = new ReadableStreamDefaultReader<R>(this);
    return new ReadableStreamAsyncIterator(reader, options?.preventCancel ?? false);
  }

  [Symbol.asyncIterator](options?: ReadableStreamIteratorOptions): ReadableStreamAsyncIterator<R> {
    return this.values(options);
  }

  #pipe(destination: WritableStream<R>, options: StreamPipeOptions | undefined): Promise<void> {
    return new Pipe(this, destination, options ?? {}).run();
  }

  // What follows is for the readers, the controllers and the other streams of the library.

  get isReadable$(): boolean {
    return this.#state === READABLE;
  }

  get isClosed$(): boolean {
    return this.#state === CLOSED;
  }

  get isErrored$(): boolean {
    return this.#state === ERRORED;
  }

  get isOfBytes$(): boolean {
    return this.#isOfBytes;
  }

  get isDisturbed$(): boolean {
    return this.#isDisturbed;
  }

  get error$(): unknown {
    return this.#error;
  }

  get waiting$(): number {
    return this.#requests.length;
  }

  get fills$(): Line<FillRequest> {
    return this.#fills;
  }

  get isFilled$(): boolean {
    return this.#byobReader !== undefined;
  }

  disturb$(): void {
    this.#isDisturbed = true;
  }

  setReader$(reader: ReadableStreamDefaultReader<R> | undefined): void {
    this.#reader = reader;
  }

  setByobReader$(reader: ReadableStreamBYOBReader | undefined): void {
    this.#byobReader = reader;
  }

  wait$(request: ReadRequest<R>): void {
    this.#requests.add(request);
  }

  give$(chunk: R): void {
    this.#requests.take()?.chunk(chunk);
  }

  /** The next chunk goes to `request`. */
  read$(request: ReadRequest<R>): void {
    this.#isDisturbed = true;
    if (this.#state === CLOSED) {
      request.close();
    } else if (this.#state === ERRORED) {
      request.fail(this.#error);
    } else {
      this.#controller?.pull$(request);
    }
  }

  fill$(view: View, least: number, request: FillRequest): void {
    this.#isDisturbed = true;
    if (this.#state === ERRORED) {
      request.fail(this.#error);
      return;
    }
    const controller: unknown = this.#controller;
    if (controller instanceof ReadableByteStreamController) {
      controller.fill$(view, least, request);
    }
  }

  end$(): void {
    this.#state = CLOSED;
    this.#reader?.setClosed$();
    this.#byobReader?.setClosed$();
    for (const request of this.#requests.takeAll()) {
      request.close();
    }
  }

  fail$(reason: unknown): void {
    this.#state = ERRORED;
    this.#error = reason;
    this.#reader?.refuseClosed$(reason);
    this.#byobReader?.refuseClosed$(reason);
    this.refuse$(reason);
  }

  /** Every request that waits ends with `reason`. */
  refuse$(reason: unknown): void {
    for (const request of this.#requests.takeAll()) {
      request.fail(reason);
    }
    for (const request of this.#fills.takeAll()) {
      request.fail(reason);
    }
  }

  release$(): void {
    this.#controller?.release$();
  }

  cancel$(reason: unknown): Promise<void> {
    this.#isDisturbed = true;
    if (this.#state === CLOSED) {
      return fulfilled();
    }
    if (this.#state === ERRORED) {
      return rejected(this.#error);
    }
    this.end$();
    for (const request of this.#fills.takeAll()) {
      request.close(undefined);
    }
    const cancelled = this.#controller?.cancel$(reason);
    return cancelled === undefined ? fulfilled() : ended(cancelled);
  }
}

/** The error of a reader that was released. */
function released(): TypeError {
  return invalidState("The reader has no stream");
}

async function ended(cancelled: Promise<unknown>): Promise<void> {
  await cancelled;
}

/** What the two kinds of reader share: the stream and the promise of its end. */
class Ending {
  #promise: Promise<void>;
  #isPending = false;

  constructor(isClosed: boolean, isErrored: boolean, error: unknown) {
    if (isErrored) {
      this.#promise = quiet(rejected(error));
    } else if (isClosed) {
      this.#promise = fulfilled();
    } else {
      this.#promise = pendingPromise();
      this.#isPending = true;
    }
  }

  get promise(): Promise<void> {
    return this.#promise;
  }

  settle(): void {
    if (this.#isPending) {
      this.#isPending = false;
      fulfilPromise(this.#promise, undefined);
    }
  }

  refuse(reason: unknown): void {
    if (this.#isPending) {
      this.#isPending = false;
      rejectPromise(this.#promise, reason);
    } else {
      this.#promise = rejected(reason);
    }
    silence(this.#promise);
  }
}

/** The request of `read`, which settles its promise. */
class Reading<R> implements ReadRequest<R> {
  readonly promise: Promise<ReadResult<R>> = pendingPromise();

  chunk(value: R): void {
    fulfilPromise(this.promise, { done: false, value });
  }

  close(): void {
    fulfilPromise(this.promise, { done: true, value: undefined });
  }

  fail(reason: unknown): void {
    rejectPromise(this.promise, reason);
  }
}

/**
 * Reads the parts of a stream one by one; nobody else reads it meanwhile.
 * @example
 * ```ts
 * const reader = new ReadableStreamDefaultReader(ReadableStream.from(["a", "b"]));
 * const first = await reader.read();
 * console.log(first.value); // a
 * ```
 */
export class ReadableStreamDefaultReader<R = unknown> {
  #stream: ReadableStream<R> | undefined;
  readonly #ending: Ending;

  constructor(stream: ReadableStream<R>) {
    if (stream.locked) {
      throw invalidState("The stream is already locked to a reader");
    }
    this.#stream = stream;
    this.#ending = new Ending(stream.isClosed$, stream.isErrored$, stream.error$);
    stream.setReader$(this);
  }

  get [Symbol.toStringTag](): string {
    return "ReadableStreamDefaultReader";
  }

  get closed(): Promise<void> {
    return this.#ending.promise;
  }

  cancel(reason?: Error): Promise<void> {
    return this.#stream?.cancel$(reason) ?? rejected(released());
  }

  read(): Promise<ReadResult<R>> {
    const stream = this.#stream;
    if (stream === undefined) {
      return rejected(released());
    }
    const reading = new Reading<R>();
    stream.read$(reading);
    return reading.promise;
  }

  releaseLock(): void {
    const stream = this.#stream;
    if (stream === undefined) {
      return;
    }
    const error = invalidState("The reader was released");
    this.#ending.refuse(error);
    stream.release$();
    stream.setReader$(undefined);
    this.#stream = undefined;
    stream.refuse$(error);
  }

  /** The stream of the reader. */
  owned$(): ReadableStream<R> {
    if (this.#stream === undefined) {
      throw released();
    }
    return this.#stream;
  }

  setClosed$(): void {
    this.#ending.settle();
  }

  refuseClosed$(reason: unknown): void {
    this.#ending.refuse(reason);
  }
}

/** The request of `read` of a reader with its own views. */
class FillReading<T extends View> implements FillRequest {
  readonly promise: Promise<ReadResult<T>> = pendingPromise();

  filled(view: View): void {
    fulfilPromise(this.promise, { done: false, value: retyped<View, T>(view) });
  }

  close(view: View | undefined): void {
    const value = retyped<View | undefined, T | undefined>(view);
    fulfilPromise(this.promise, { done: true, value });
  }

  fail(reason: unknown): void {
    rejectPromise(this.promise, reason);
  }
}

/**
 * Reads the bytes of a stream into memory that you give it.
 * @example
 * ```ts
 * const reader = new ReadableStreamBYOBReader(new Blob(["hello"]).stream());
 * const { value } = await reader.read(new Uint8Array(2));
 * console.log(value?.length); // 2
 * ```
 */
export class ReadableStreamBYOBReader {
  #stream: ReadableStream<Uint8Array> | undefined;
  readonly #ending: Ending;

  constructor(stream: ReadableStream<Uint8Array>) {
    if (stream.locked) {
      throw invalidState("The stream is already locked to a reader");
    }
    if (!stream.isOfBytes$) {
      const error = new TypeError("The stream is not one of bytes");
      error.code = "ERR_INVALID_ARG_VALUE";
      throw error;
    }
    this.#stream = stream;
    this.#ending = new Ending(stream.isClosed$, stream.isErrored$, stream.error$);
    stream.setByobReader$(this);
  }

  get [Symbol.toStringTag](): string {
    return "ReadableStreamBYOBReader";
  }

  get closed(): Promise<void> {
    return this.#ending.promise;
  }

  cancel(reason?: Error): Promise<void> {
    return this.#stream?.cancel$(reason) ?? rejected(released());
  }

  async read<T extends View>(view: T, options?: { min?: number }): Promise<ReadResult<T>> {
    checkView(view);
    if (view.byteLength === 0 || view.buffer.byteLength === 0 || view.buffer.detached) {
      throw invalidState("The view has no room for bytes");
    }
    const least = options?.min ?? 1;
    if (!Number.isInteger(least) || least < 1) {
      const error = new TypeError("`min` is a whole number greater than 0");
      error.code = "ERR_INVALID_ARG_VALUE";
      throw error;
    }
    if (least > view.byteLength / view.width$()) {
      const error = new RangeError("`min` is greater than the elements of the view");
      error.code = "ERR_OUT_OF_RANGE";
      throw error;
    }
    const reading = new FillReading<T>();
    this.owned$().fill$(view, least, reading);
    return reading.promise;
  }

  releaseLock(): void {
    const stream = this.#stream;
    if (stream === undefined) {
      return;
    }
    const error = invalidState("The reader was released");
    this.#ending.refuse(error);
    stream.release$();
    stream.setByobReader$(undefined);
    this.#stream = undefined;
    stream.refuse$(error);
  }

  owned$(): ReadableStream<Uint8Array> {
    if (this.#stream === undefined) {
      throw released();
    }
    return this.#stream;
  }

  setClosed$(): void {
    this.#ending.settle();
  }

  refuseClosed$(reason: unknown): void {
    this.#ending.refuse(reason);
  }
}

/**
 * What a loop with `for await` takes the parts of a stream from.
 * @example
 * ```ts
 * const letters = ReadableStream.from(["a", "b"]);
 * for await (const letter of letters.values({ preventCancel: true })) {
 *   console.log(letter);
 * }
 * ```
 */
export class ReadableStreamAsyncIterator<R> {
  readonly #reader: ReadableStreamDefaultReader<R>;
  readonly #isKept: boolean;
  /** The step before, which the next one waits for. */
  #last: Promise<unknown> | undefined = undefined;
  #isDone = false;

  constructor(reader: ReadableStreamDefaultReader<R>, isKept: boolean) {
    this.#reader = reader;
    this.#isKept = isKept;
  }

  next(): Promise<IteratorResult<R, undefined>> {
    const step = this.#last === undefined ? this.#step() : this.#stepAfter(this.#last);
    this.#last = step;
    return step;
  }

  return(value?: undefined): Promise<IteratorResult<R, undefined>> {
    const step = this.#finish(this.#last, value);
    this.#last = step;
    return step;
  }

  [Symbol.asyncIterator](): ReadableStreamAsyncIterator<R> {
    return this;
  }

  async [Symbol.asyncDispose](): Promise<void> {
    await this.return();
  }

  async #stepAfter(last: Promise<unknown>): Promise<IteratorResult<R, undefined>> {
    await endsWell(last);
    return this.#step();
  }

  async #step(): Promise<IteratorResult<R, undefined>> {
    if (this.#isDone) {
      return { done: true, value: undefined };
    }
    let result: ReadResult<R>;
    try {
      result = await this.#reader.read();
    } catch (error) {
      this.#isDone = true;
      this.#reader.releaseLock();
      throw error;
    }
    if (result.done) {
      this.#isDone = true;
      this.#reader.releaseLock();
      return { done: true, value: undefined };
    }
    return { done: false, value: result.value };
  }

  async #finish(last: Promise<unknown> | undefined, value: undefined): Promise<
    IteratorResult<R, undefined>
  > {
    if (last !== undefined) {
      await endsWell(last);
    }
    if (this.#isDone) {
      return { done: true, value };
    }
    this.#isDone = true;
    if (this.#isKept) {
      this.#reader.releaseLock();
    } else {
      const cancelled = this.#reader.cancel();
      this.#reader.releaseLock();
      await cancelled;
    }
    return { done: true, value };
  }
}

/** A stream with what `iterable` gives, a value at a time. */
function streamOf<R>(iterable: Iterable<R> | AsyncIterable<R>): ReadableStream<R> {
  const steps = stepsOf<R>(iterable);
  return new ReadableStream<R>(
    {
      pull: async (controller) => {
        const step = await steps.next();
        if (step.done === true) {
          controller.close();
        } else {
          const own: ReadableStreamDefaultController<R> = retyped(controller);
          own.enqueue(step.value);
        }
      },
      cancel: () => steps.close(),
    },
    { highWaterMark: 0 },
  );
}
