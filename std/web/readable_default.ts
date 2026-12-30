// `ReadableStreamDefaultController`: the chunks that a source gives wait here for the readers.
import { detached } from "../lang/native.ts";
import {
  type ControlledStream,
  Puller,
  ReadableController,
  type ReadRequest,
} from "./readable_controller.ts";
import { begun, ChunkQueue, invalidState, promised, type Size } from "./stream_parts.ts";

/** What gives the chunks. */
export interface DefaultSource<R> {
  cancel?: (reason?: unknown) => void | PromiseLike<void>;
  pull?: (controller: ReadableStreamDefaultController<R>) => void | PromiseLike<void>;
  start?: (controller: ReadableStreamDefaultController<R>) => unknown;
}

/**
 * What the source of a stream uses to give its parts.
 * @example
 * ```ts
 * const letters = new ReadableStream<string>({
 *   start(controller) {
 *     controller.enqueue("a");
 *     controller.close();
 *   },
 * });
 * for await (const letter of letters) {
 *   console.log(letter);
 * }
 * ```
 */
export class ReadableStreamDefaultController<R = unknown> extends ReadableController<R> {
  readonly #stream: ControlledStream<R>;
  /** What the program gave, until nothing calls it any more. */
  #source: DefaultSource<R> | undefined;
  #size: Size<R> | undefined;
  readonly #highWaterMark: number;
  readonly #queue: ChunkQueue<R> = new ChunkQueue();
  readonly #puller: Puller;
  #isStarted = false;
  #isEndAsked = false;

  constructor(
    stream?: ControlledStream<R>,
    source?: DefaultSource<R>,
    highWaterMark: number = 0,
    size?: Size<R>,
  ) {
    super();
    if (stream === undefined || source === undefined) {
      throw new TypeError("Illegal constructor");
    }
    this.#stream = stream;
    this.#source = source;
    this.#highWaterMark = highWaterMark;
    this.#size = size;
    this.#puller = new Puller(
      () => this.#isPullWanted(),
      () => promised(() => this.#source?.pull?.(this)),
      (reason) => this.fail$(reason),
    );
  }

  get [Symbol.toStringTag](): string {
    return "ReadableStreamDefaultController";
  }

  get desiredSize(): number | null {
    if (this.#stream.isReadable$) {
      return this.#highWaterMark - this.#queue.total;
    }
    return this.#stream.isErrored$ ? null : 0;
  }

  close(): void {
    this.#check();
    this.#isEndAsked = true;
    if (this.#queue.isEmpty) {
      this.#forgetSource();
      this.#stream.end$();
    }
  }

  enqueue(chunk: R): void {
    this.#check();
    if (this.#stream.waiting$ > 0) {
      this.#stream.give$(chunk);
    } else {
      try {
        this.#queue.add(chunk, this.#size === undefined ? 1 : this.#size(chunk));
      } catch (error) {
        this.fail$(error);
        throw error;
      }
    }
    this.#puller.ask();
  }

  error(e?: Error): void {
    this.fail$(e);
  }

  // What follows is for the streams of the library.

  /** Calls the `start` of the source, whose error goes to who makes the stream. */
  start$(): void {
    const started = this.#source?.start?.(this);
    detached(this.#started(started));
  }

  /** Whether `enqueue` and `close` may be called. */
  get isOpen$(): boolean {
    return !this.#isEndAsked && this.#stream.isReadable$;
  }

  get isFull$(): boolean {
    return !this.#isPullWanted();
  }

  fail$(reason: unknown): void {
    if (this.#stream.isReadable$) {
      this.#queue.clear();
      this.#forgetSource();
      this.#stream.fail$(reason);
    }
  }

  override cancel$(reason: unknown): Promise<unknown> {
    this.#queue.clear();
    const source = this.#source;
    const done = promised(() => source?.cancel?.(reason));
    this.#forgetSource();
    return done;
  }

  override pull$(request: ReadRequest<R>): void {
    const taken = this.#queue.take();
    if (taken === undefined) {
      this.#stream.wait$(request);
      this.#puller.ask();
      return;
    }
    if (this.#isEndAsked && this.#queue.isEmpty) {
      this.#forgetSource();
      this.#stream.end$();
    } else {
      this.#puller.ask();
    }
    request.chunk(taken.chunk);
  }

  override release$(): void {}

  async #started(started: unknown): Promise<void> {
    try {
      await begun(started);
    } catch (error) {
      this.fail$(error);
      return;
    }
    this.#isStarted = true;
    this.#puller.ask();
  }

  #isPullWanted(): boolean {
    if (!this.isOpen$ || !this.#isStarted) {
      return false;
    }
    return this.#stream.waiting$ > 0 || this.#highWaterMark - this.#queue.total > 0;
  }

  #forgetSource(): void {
    this.#source = undefined;
    this.#size = undefined;
  }

  #check(): void {
    if (!this.isOpen$) {
      throw invalidState("The stream is closed or has an error");
    }
  }
}
