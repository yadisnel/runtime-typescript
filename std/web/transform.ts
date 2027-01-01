// `TransformStream` and its controller: what goes into its writable end comes out of its readable one.
import { fulfilPromise, pendingPromise, retyped } from "../lang/native.ts";
import { ReadableStream } from "./readable.ts";
import type { ReadableStreamDefaultController } from "./readable_default.ts";
import { highWaterMarkOf, invalidState, promised, type QueuingStrategy } from "./stream_parts.ts";
import { WritableStream } from "./writable.ts";

/** What a `TransformStream` does with each chunk. */
export interface Transformer<I, O> {
  cancel?: (reason: unknown) => void | PromiseLike<void>;
  flush?: (controller: TransformStreamDefaultController<O>) => void | PromiseLike<void>;
  readableType?: undefined;
  start?: (controller: TransformStreamDefaultController<O>) => unknown;
  transform?: (chunk: I, controller: TransformStreamDefaultController<O>) =>
    | void
    | PromiseLike<void>;
  writableType?: undefined;
}

/** What the controller asks of its stream. */
interface Output<O> {
  readonly desiredSize$: number | null;
  put$(chunk: O): void;
  drained$(): Promise<void>;
  fail$(reason: unknown): void;
  end$(): void;
}

/**
 * What a transformation uses to give its results.
 * @example
 * ```ts
 * const firstOnly = new TransformStream<string, string>({
 *   transform(chunk, controller) {
 *     controller.enqueue(chunk);
 *     controller.terminate();
 *   },
 * });
 * ```
 */
export class TransformStreamDefaultController<O = unknown> {
  readonly #output: Output<O>;

  constructor(output?: Output<O>) {
    if (output === undefined) {
      throw new TypeError("Illegal constructor");
    }
    this.#output = output;
  }

  get [Symbol.toStringTag](): string {
    return "TransformStreamDefaultController";
  }

  get desiredSize(): number | null {
    return this.#output.desiredSize$;
  }

  enqueue(chunk: O): void {
    this.#output.put$(chunk);
  }

  /** Fulfilled when the reader wants more, for a chunk that gives many. */
  drained$(): Promise<void> {
    return this.#output.drained$();
  }

  error(reason?: Error): void {
    this.#output.fail$(reason);
  }

  terminate(): void {
    this.#output.end$();
  }
}

/**
 * Changes the parts of a stream as they go through.
 * @example
 * ```ts
 * const loud = new TransformStream<string, string>({
 *   transform(chunk, controller) {
 *     controller.enqueue(chunk.toUpperCase());
 *   },
 * });
 * for await (const text of ReadableStream.from(["hi"]).pipeThrough(loud)) {
 *   console.log(text);
 * }
 * ```
 */
export class TransformStream<I = unknown, O = unknown> implements Output<O> {
  readonly readable: ReadableStream<O>;
  readonly writable: WritableStream<I>;
  /** What the program gave, until nothing calls it any more. */
  #transformer: Transformer<I, O> | undefined;
  readonly #controller: TransformStreamDefaultController<O>;
  #output: ReadableStreamDefaultController<O> | undefined = undefined;
  /** Whether nobody reads as fast as the chunks come. */
  #isHeld = true;
  /** Fulfilled when `#isHeld` changes. */
  #change: Promise<void> = pendingPromise();
  /** The end by `cancel` or by `abort`, or by `close`: only the first counts. */
  #finish: Promise<void> | undefined = undefined;

  constructor(
    transformer?: Transformer<I, O>,
    writableStrategy?: QueuingStrategy<I>,
    readableStrategy?: QueuingStrategy<O>,
  ) {
    const given = transformer ?? {};
    this.#transformer = given;
    this.#controller = new TransformStreamDefaultController(this);
    const started = pendingPromise<void>();
    this.writable = new WritableStream<I>(
      {
        start: () => started,
        write: (chunk) => this.#write(chunk),
        close: () => this.#close(),
        abort: (reason) => this.#abort(reason),
      },
      writableStrategy,
    );
    const size = readableStrategy?.size;
    const highWaterMark = highWaterMarkOf(readableStrategy?.highWaterMark, 0);
    this.readable = new ReadableStream<O>(
      {
        start: (controller) => {
          const own: ReadableStreamDefaultController<O> = retyped(controller);
          this.#output = own;
          return started;
        },
        pull: () => this.#pull(),
        cancel: (reason) => this.#cancel(reason),
      },
      size === undefined ? { highWaterMark } : { size, highWaterMark },
    );
    const start = given.start?.(this.#controller);
    fulfilPromise(started, start);
  }

  get [Symbol.toStringTag](): string {
    return "TransformStream";
  }

  // What the controller asks.

  get desiredSize$(): number | null {
    return this.#owned().desiredSize;
  }

  put$(chunk: O): void {
    const output = this.#owned();
    if (!output.isOpen$) {
      throw invalidState("The readable end is closed or has an error");
    }
    try {
      output.enqueue(chunk);
    } catch (error) {
      this.#failWritable(error);
      throw this.readable.error$;
    }
    if (output.isFull$ !== this.#isHeld) {
      this.#hold(true);
    }
  }

  async drained$(): Promise<void> {
    if (this.#isHeld) {
      await this.#change;
      if (this.writable.isErroring$) {
        throw this.writable.error$;
      }
    }
  }

  fail$(reason: unknown): void {
    this.#owned().fail$(reason);
    this.#failWritable(reason);
  }

  end$(): void {
    const output = this.#owned();
    if (output.isOpen$) {
      output.close();
    }
    this.#failWritable(invalidState("The stream was terminated"));
  }

  #owned(): ReadableStreamDefaultController<O> {
    if (this.#output === undefined) {
      throw invalidState("The stream has not started");
    }
    return this.#output;
  }

  #hold(isHeld: boolean): void {
    fulfilPromise(this.#change, undefined);
    this.#change = pendingPromise();
    this.#isHeld = isHeld;
  }

  #failWritable(reason: unknown): void {
    this.#transformer = undefined;
    this.writable.fail$(reason);
    if (this.#isHeld) {
      this.#hold(false);
    }
  }

  async #write(chunk: I): Promise<void> {
    // With room the chunk is transformed at once: whoever cancels right after this write does not lose it.
    if (this.#isHeld) {
      await this.drained$();
    }
    const transformer = this.#transformer;
    if (transformer === undefined) {
      throw await this.#reason();
    }
    try {
      if (transformer.transform === undefined) {
        this.put$(retyped<I, O>(chunk));
      } else {
        await transformer.transform(chunk, this.#controller);
      }
    } catch (error) {
      this.fail$(error);
      throw error;
    }
  }

  /** Why the writable end fails, when the cancel of the readable one that is under way ends. */
  async #reason(): Promise<unknown> {
    try {
      await this.#finish;
    } catch {
      // Its error is the one of the writable end.
      return this.writable.error$;
    }
    return this.writable.error$;
  }

  #pull(): Promise<void> {
    this.#hold(false);
    return this.#change;
  }

  #abort(reason: unknown): Promise<void> {
    this.#finish ??= this.#aborted(reason);
    return this.#finish;
  }

  async #aborted(reason: unknown): Promise<void> {
    const transformer = this.#transformer;
    this.#transformer = undefined;
    try {
      await promised(() => transformer?.cancel?.(reason));
    } catch (error) {
      this.#owned().fail$(error);
      throw error;
    }
    if (this.readable.isErrored$) {
      throw this.readable.error$;
    }
    this.#owned().fail$(reason);
  }

  #cancel(reason: unknown): Promise<void> {
    this.#finish ??= this.#cancelled(reason);
    return this.#finish;
  }

  async #cancelled(reason: unknown): Promise<void> {
    const transformer = this.#transformer;
    this.#transformer = undefined;
    try {
      await promised(() => transformer?.cancel?.(reason));
    } catch (error) {
      this.#failWritable(error);
      throw error;
    }
    if (this.writable.isErrored$) {
      throw this.writable.error$;
    }
    this.#failWritable(reason);
  }

  #close(): Promise<void> {
    this.#finish ??= this.#closed();
    return this.#finish;
  }

  async #closed(): Promise<void> {
    const transformer = this.#transformer;
    this.#transformer = undefined;
    try {
      await promised(() => transformer?.flush?.(this.#controller));
    } catch (error) {
      this.#owned().fail$(error);
      throw error;
    }
    if (this.readable.isErrored$) {
      throw this.readable.error$;
    }
    const output = this.#owned();
    if (output.isOpen$) {
      output.close();
    }
  }
}
