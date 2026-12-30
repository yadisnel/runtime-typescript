// `WritableStream`, its writer and its controller. The names of the steps are those of the Streams
// standard; the stream holds what the standard gives to its controller, which only has what a sink may use.
import { detached, fulfilPromise, pendingPromise, rejectPromise } from "../lang/native.ts";
import { AbortController, type AbortSignal } from "./abort.ts";
import {
  ChunkQueue,
  fulfilled,
  highWaterMarkOf,
  begun,
  invalidState,
  Line,
  promised,
  type QueuingStrategy,
  quiet,
  rejected,
  silence,
  type Size,
} from "./stream_parts.ts";

const WRITABLE = 0;
const CLOSED = 1;
/** An error came and what is under way has not ended yet. */
const ERRORING = 2;
const ERRORED = 3;

/** The error of a writer that was released. */
function released(): TypeError {
  return invalidState("The writer has no stream");
}

/** Where a `WritableStream` writes its chunks. */
export interface UnderlyingSink<W> {
  abort?: (reason?: unknown) => void | PromiseLike<void>;
  close?: () => void | PromiseLike<void>;
  start?: (controller: WritableStreamDefaultController) => unknown;
  type?: undefined;
  write?: (chunk: W, controller: WritableStreamDefaultController) => void | PromiseLike<void>;
}

/**
 * What a sink uses to fail its stream.
 * @example
 * ```ts
 * const sink = new WritableStream<string>({
 *   write(chunk, controller) {
 *     if (chunk === "") controller.error(new Error("nothing to write"));
 *   },
 * });
 * ```
 */
export class WritableStreamDefaultController {
  readonly #signal: AbortSignal;
  readonly #fail: (reason: unknown) => void;

  constructor(signal?: AbortSignal, fail?: (reason: unknown) => void) {
    if (signal === undefined || fail === undefined) {
      throw new TypeError("Illegal constructor");
    }
    this.#signal = signal;
    this.#fail = fail;
  }

  get [Symbol.toStringTag](): string {
    return "WritableStreamDefaultController";
  }

  get signal(): AbortSignal {
    return this.#signal;
  }

  error(e?: Error): void {
    this.#fail(e);
  }
}

/** An `abort` that waits for what is under way. */
interface PendingAbort {
  readonly promise: Promise<void>;
  readonly reason: unknown;
  readonly wasErroring: boolean;
}

/**
 * Where you write data by parts.
 * @example
 * ```ts
 * const seen: string[] = [];
 * const sink = new WritableStream<string>({
 *   write(chunk) {
 *     seen.push(chunk);
 *   },
 * });
 * await ReadableStream.from(["a", "b"]).pipeTo(sink);
 * console.log(seen.join()); // a,b
 * ```
 */
export class WritableStream<W = unknown> {
  #state = WRITABLE;
  #error: unknown = undefined;
  #writer: WritableStreamDefaultWriter<W> | undefined = undefined;
  /** What the program gave, until nothing calls it any more. */
  #sink: UnderlyingSink<W> | undefined;
  #size: Size<W> | undefined;
  readonly #highWaterMark: number;
  readonly #queue: ChunkQueue<W> = new ChunkQueue();
  readonly #aborter = new AbortController();
  readonly #controller: WritableStreamDefaultController;
  #isStarted = false;
  #isFull = false;
  /** Whether the end goes after the chunks of the queue. */
  #isEndQueued = false;
  /** The promises of the chunks of the queue. */
  readonly #writes: Line<Promise<void>> = new Line();
  #writeUnderWay: Promise<void> | undefined = undefined;
  #close: Promise<void> | undefined = undefined;
  #closeUnderWay: Promise<void> | undefined = undefined;
  #pendingAbort: PendingAbort | undefined = undefined;

  constructor(underlyingSink?: UnderlyingSink<W>, strategy?: QueuingStrategy<W>) {
    const sink = underlyingSink ?? {};
    this.#sink = sink;
    this.#size = strategy?.size;
    this.#highWaterMark = highWaterMarkOf(strategy?.highWaterMark, 1);
    this.#isFull = this.#hasNoRoom();
    this.#controller = new WritableStreamDefaultController(this.#aborter.signal, (reason) =>
      this.fail$(reason));
    const started = sink.start?.(this.#controller);
    detached(this.#start(started));
  }

  get [Symbol.toStringTag](): string {
    return "WritableStream";
  }

  get locked(): boolean {
    return this.#writer !== undefined;
  }

  abort(reason?: Error): Promise<void> {
    return this.locked
      ? rejected(invalidState("The stream is locked to a writer"))
      : this.abort$(reason);
  }

  close(): Promise<void> {
    return this.locked ? rejected(invalidState("The stream is locked to a writer")) : this.close$();
  }

  getWriter(): WritableStreamDefaultWriter<W> {
    return new WritableStreamDefaultWriter(this);
  }

  // What follows is for the writer, the pipes and the transform streams.

  get isWritable$(): boolean {
    return this.#state === WRITABLE;
  }

  get isErroring$(): boolean {
    return this.#state === ERRORING;
  }

  get isErrored$(): boolean {
    return this.#state === ERRORED;
  }

  get isClosed$(): boolean {
    return this.#state === CLOSED;
  }

  get isFull$(): boolean {
    return this.#isFull;
  }

  /** Whether the end is in the queue or on its way. */
  get isClosing$(): boolean {
    return this.#close !== undefined || this.#closeUnderWay !== undefined;
  }

  get error$(): unknown {
    return this.#error;
  }

  get desiredSize$(): number | null {
    if (this.#state === ERRORED || this.#state === ERRORING) {
      return null;
    }
    return this.#state === CLOSED ? 0 : this.#highWaterMark - this.#queue.total;
  }

  setWriter$(writer: WritableStreamDefaultWriter<W> | undefined): void {
    this.#writer = writer;
  }

  abort$(reason: unknown): Promise<void> {
    if (this.#state === CLOSED || this.#state === ERRORED) {
      return fulfilled();
    }
    this.#aborter.abort(reason instanceof Error ? reason : undefined);
    // A listener of the signal may have changed the state.
    if (this.isClosed$ || this.isErrored$) {
      return fulfilled();
    }
    if (this.#pendingAbort !== undefined) {
      return this.#pendingAbort.promise;
    }
    const wasErroring = this.isErroring$;
    const promise = pendingPromise<void>();
    this.#pendingAbort = { promise, reason: wasErroring ? undefined : reason, wasErroring };
    if (!wasErroring) {
      this.#startErroring(reason);
    }
    return promise;
  }

  close$(): Promise<void> {
    if (this.isClosing$) {
      return rejected(invalidState("The stream is already closing"));
    }
    if (this.#state === CLOSED || this.#state === ERRORED) {
      return rejected(invalidState("The stream is closed or has an error"));
    }
    const promise = pendingPromise<void>();
    this.#close = promise;
    if (this.#isFull && this.#state === WRITABLE) {
      this.#writer?.setReady$();
    }
    this.#isEndQueued = true;
    this.#advance();
    return promise;
  }

  write$(chunk: W, writer: WritableStreamDefaultWriter<W>): Promise<void> {
    const size = this.#sizeOf(chunk);
    if (this.#writer !== writer) {
      return rejected(released());
    }
    if (this.#state === ERRORED || this.#state === ERRORING) {
      return rejected(this.#error);
    }
    if (this.isClosing$ || this.#state === CLOSED) {
      return rejected(invalidState("The stream is closing or closed"));
    }
    const promise = pendingPromise<void>();
    this.#writes.add(promise);
    try {
      this.#queue.add(chunk, size);
    } catch (error) {
      this.fail$(error);
      return promise;
    }
    this.#updateRoom();
    this.#advance();
    return promise;
  }

  /** The stream gets the error `reason`, unless it is closed or has one. */
  fail$(reason: unknown): void {
    if (this.#state === WRITABLE) {
      this.#forgetSink();
      this.#startErroring(reason);
    }
  }

  async #start(started: unknown): Promise<void> {
    try {
      await begun(started);
    } catch (error) {
      this.#isStarted = true;
      this.#refuse(error);
      return;
    }
    this.#isStarted = true;
    this.#advance();
  }

  #hasNoRoom(): boolean {
    return this.#highWaterMark - this.#queue.total <= 0;
  }

  #sizeOf(chunk: W): number {
    const size = this.#size;
    if (size === undefined) {
      return 1;
    }
    try {
      return size(chunk);
    } catch (error) {
      this.fail$(error);
      return 1;
    }
  }

  #updateRoom(): void {
    if (this.isClosing$ || this.#state !== WRITABLE) {
      return;
    }
    const isFull = this.#hasNoRoom();
    if (isFull !== this.#isFull) {
      if (isFull) {
        this.#writer?.setWaiting$();
      } else {
        this.#writer?.setReady$();
      }
    }
    this.#isFull = isFull;
  }

  #forgetSink(): void {
    this.#sink = undefined;
    this.#size = undefined;
  }

  /** Gives the sink the next chunk or the end, when nothing is under way. */
  #advance(): void {
    if (!this.#isStarted || this.#writeUnderWay !== undefined) {
      return;
    }
    if (this.#state === ERRORING) {
      this.#finishErroring();
      return;
    }
    const next = this.#queue.first();
    if (next !== undefined) {
      detached(this.#writeOne(next.chunk));
    } else if (this.#isEndQueued) {
      this.#isEndQueued = false;
      detached(this.#writeEnd());
    }
  }

  async #writeOne(chunk: W): Promise<void> {
    const promise = this.#writes.take();
    this.#writeUnderWay = promise;
    const sink = this.#sink;
    try {
      await promised(() => sink?.write?.(chunk, this.#controller));
    } catch (error) {
      if (this.#state === WRITABLE) {
        this.#forgetSink();
      }
      this.#writeUnderWay = undefined;
      if (promise !== undefined) {
        rejectPromise(promise, error);
      }
      this.#refuse(error);
      return;
    }
    this.#writeUnderWay = undefined;
    if (promise !== undefined) {
      fulfilPromise(promise, undefined);
    }
    this.#queue.take();
    this.#updateRoom();
    this.#advance();
  }

  async #writeEnd(): Promise<void> {
    const promise = this.#close;
    this.#closeUnderWay = promise;
    this.#close = undefined;
    const sink = this.#sink;
    const closed = promised(() => sink?.close?.());
    this.#forgetSink();
    try {
      await closed;
    } catch (error) {
      this.#closeUnderWay = undefined;
      if (promise !== undefined) {
        rejectPromise(promise, error);
      }
      this.#settleAbort(error, true);
      this.#refuse(error);
      return;
    }
    this.#closeUnderWay = undefined;
    if (promise !== undefined) {
      fulfilPromise(promise, undefined);
    }
    if (this.#state === ERRORING) {
      // The end came before the error had an effect.
      this.#error = undefined;
      this.#settleAbort(undefined, false);
    }
    this.#state = CLOSED;
    this.#writer?.setClosed$();
  }

  #settleAbort(error: unknown, isRefused: boolean): void {
    const pending = this.#pendingAbort;
    if (pending === undefined) {
      return;
    }
    this.#pendingAbort = undefined;
    if (isRefused) {
      rejectPromise(pending.promise, error);
    } else {
      fulfilPromise(pending.promise, undefined);
    }
  }

  /** What the sink did ended with `error`. */
  #refuse(error: unknown): void {
    if (this.#state === WRITABLE) {
      this.#startErroring(error);
    } else {
      this.#finishErroring();
    }
  }

  #startErroring(reason: unknown): void {
    this.#state = ERRORING;
    this.#error = reason;
    this.#writer?.refuseReady$(reason);
    if (this.#isStarted && this.#writeUnderWay === undefined && this.#closeUnderWay === undefined) {
      this.#finishErroring();
    }
  }

  #finishErroring(): void {
    this.#state = ERRORED;
    this.#queue.clear();
    this.#isEndQueued = false;
    for (const promise of this.#writes.takeAll()) {
      rejectPromise(promise, this.#error);
    }
    const pending = this.#pendingAbort;
    if (pending === undefined) {
      this.#refuseClose();
      return;
    }
    if (pending.wasErroring) {
      this.#settleAbort(this.#error, true);
      this.#refuseClose();
      return;
    }
    this.#pendingAbort = undefined;
    const sink = this.#sink;
    const done = promised(() => sink?.abort?.(pending.reason));
    this.#forgetSink();
    detached(this.#finishAbort(pending.promise, done));
  }

  async #finishAbort(promise: Promise<void>, done: Promise<unknown>): Promise<void> {
    try {
      await done;
      fulfilPromise(promise, undefined);
    } catch (error) {
      rejectPromise(promise, error);
    }
    this.#refuseClose();
  }

  #refuseClose(): void {
    const close = this.#close;
    if (close !== undefined) {
      this.#close = undefined;
      rejectPromise(close, this.#error);
    }
    this.#writer?.refuseClosed$(this.#error);
  }
}

/**
 * Writes the parts of a stream one by one; nobody else writes to it meanwhile.
 * @example
 * ```ts
 * const sink = new WritableStream<string>({
 *   write(chunk) {
 *     console.log(chunk);
 *   },
 * });
 * const writer = sink.getWriter();
 * await writer.write("hello");
 * await writer.close();
 * ```
 */
export class WritableStreamDefaultWriter<W = unknown> {
  #stream: WritableStream<W> | undefined;
  #ready: Promise<void>;
  #isReadyPending = false;
  #closed: Promise<void>;
  #isClosedPending = false;

  constructor(stream: WritableStream<W>) {
    if (stream.locked) {
      throw invalidState("The stream is already locked to a writer");
    }
    this.#stream = stream;
    if (stream.isErrored$ || stream.isErroring$) {
      this.#ready = quiet(rejected(stream.error$));
    } else if (stream.isWritable$ && !stream.isClosing$ && stream.isFull$) {
      this.#ready = pendingPromise();
      this.#isReadyPending = true;
    } else {
      this.#ready = fulfilled();
    }
    if (stream.isErrored$) {
      this.#closed = quiet(rejected(stream.error$));
    } else if (stream.isClosed$) {
      this.#closed = fulfilled();
    } else {
      this.#closed = pendingPromise();
      this.#isClosedPending = true;
    }
    stream.setWriter$(this);
  }

  get [Symbol.toStringTag](): string {
    return "WritableStreamDefaultWriter";
  }

  get closed(): Promise<void> {
    return this.#closed;
  }

  get ready(): Promise<void> {
    return this.#ready;
  }

  get desiredSize(): number | null {
    return this.#owned().desiredSize$;
  }

  abort(reason?: Error): Promise<void> {
    return this.#stream?.abort$(reason) ?? rejected(released());
  }

  close(): Promise<void> {
    return this.#stream?.close$() ?? rejected(released());
  }

  releaseLock(): void {
    const stream = this.#stream;
    if (stream === undefined) {
      return;
    }
    const error = invalidState("The writer was released");
    this.refuseReady$(error);
    this.refuseClosed$(error);
    stream.setWriter$(undefined);
    this.#stream = undefined;
  }

  write(chunk: W): Promise<void> {
    const stream = this.#stream;
    return stream === undefined ? rejected(released()) : stream.write$(chunk, this);
  }

  #owned(): WritableStream<W> {
    if (this.#stream === undefined) {
      throw released();
    }
    return this.#stream;
  }

  // What the stream tells its writer.

  setWaiting$(): void {
    this.#ready = pendingPromise();
    this.#isReadyPending = true;
  }

  setReady$(): void {
    if (this.#isReadyPending) {
      this.#isReadyPending = false;
      fulfilPromise(this.#ready, undefined);
    }
  }

  refuseReady$(reason: unknown): void {
    if (this.#isReadyPending) {
      this.#isReadyPending = false;
      rejectPromise(this.#ready, reason);
    } else {
      this.#ready = rejected(reason);
    }
    silence(this.#ready);
  }

  setClosed$(): void {
    if (this.#isClosedPending) {
      this.#isClosedPending = false;
      fulfilPromise(this.#closed, undefined);
    }
  }

  refuseClosed$(reason: unknown): void {
    if (this.#isClosedPending) {
      this.#isClosedPending = false;
      rejectPromise(this.#closed, reason);
    } else {
      this.#closed = rejected(reason);
    }
    silence(this.#closed);
  }
}
