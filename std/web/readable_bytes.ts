// The streams of bytes: `ReadableByteStreamController`, `ReadableStreamBYOBRequest` and the views that a
// reader gives to be filled. The bytes go into the view of the reader when it waits for them, with no copy between.
import { type ArrayBuffer, checkView, type View } from "../lang/array_buffer.ts";
import { detached } from "../lang/native.ts";
import { Uint8Array } from "../lang/typed_arrays.ts";
import {
  type ControlledStream,
  Puller,
  ReadableController,
  type ReadRequest,
} from "./readable_controller.ts";
import { begun, invalidState, Line, promised } from "./stream_parts.ts";

export interface ByteSource {
  autoAllocateChunkSize?: number;
  cancel?: (reason?: unknown) => void | PromiseLike<void>;
  pull?: (controller: ReadableByteStreamController) => void | PromiseLike<void>;
  start?: (controller: ReadableByteStreamController) => unknown;
}

/** Where a reader waits for its view to be filled. */
export interface FillRequest {
  /** The view has bytes. */
  filled(view: View): void;
  /** The stream ended; `view` has the memory of the reader, or none when it was cancelled. */
  close(view: View | undefined): void;
  fail(reason: unknown): void;
}

/** What a stream of bytes has besides: the requests of a reader with its own views. */
export interface ByteStream extends ControlledStream<Uint8Array> {
  readonly fills$: Line<FillRequest>;
  /** Whether the reader gives its own views. */
  readonly isFilled$: boolean;
}

/** Bytes that wait in the stream. */
interface Piece {
  readonly buffer: ArrayBuffer;
  start: number;
  length: number;
}

/** A view to fill. */
interface Filling {
  buffer: ArrayBuffer;
  /** How many bytes `buffer` had. */
  readonly room: number;
  readonly start: number;
  readonly length: number;
  filled: number;
  /** With how many bytes the reader has enough. */
  readonly least: number;
  readonly width: number;
  /** What the reader gave, which says the class of what it gets; none for one of `autoAllocateChunkSize`. */
  readonly like: View | undefined;
  /** Whether a reader waits for it: one whose reader left does not. */
  isWanted: boolean;
}

function rangeError(message: string): RangeError {
  const error = new RangeError(message);
  error.code = "ERR_OUT_OF_RANGE";
  return error;
}

function invalidView(message: string): TypeError {
  const error = new TypeError(message);
  error.code = "ERR_INVALID_ARG_VALUE";
  return error;
}

/**
 * The memory that a reader gave, for the source to fill.
 * @example
 * ```ts
 * function fill(request: ReadableStreamBYOBRequest): void {
 *   const { view } = request;
 *   if (view === null) return;
 *   new Uint8Array(view.buffer, view.byteOffset, view.byteLength).fill(7);
 *   request.respond(view.byteLength);
 * }
 * ```
 */
export class ReadableStreamBYOBRequest {
  #controller: ReadableByteStreamController | undefined;
  #view: Uint8Array | null;

  constructor(controller?: ReadableByteStreamController, view?: Uint8Array) {
    if (controller === undefined || view === undefined) {
      throw new TypeError("Illegal constructor");
    }
    this.#controller = controller;
    this.#view = view;
  }

  get [Symbol.toStringTag](): string {
    return "ReadableStreamBYOBRequest";
  }

  get view(): Uint8Array | null {
    return this.#view;
  }

  respond(bytesWritten: number): void {
    const controller = this.#owned();
    if (this.#view === null || this.#view.buffer.detached) {
      throw invalidState("The buffer of the request was already given");
    }
    controller.respond$(bytesWritten);
  }

  respondWithNewView(view: View): void {
    const controller = this.#owned();
    checkView(view);
    if (view.buffer.detached) {
      throw invalidState("The buffer of the view is detached");
    }
    controller.respondWith$(view);
  }

  /** The request has its answer. */
  forget$(): void {
    this.#controller = undefined;
    this.#view = null;
  }

  #owned(): ReadableByteStreamController {
    if (this.#controller === undefined) {
      throw invalidState("The request has already an answer");
    }
    return this.#controller;
  }
}

/**
 * What the source of a stream of bytes uses to give them.
 * @example
 * ```ts
 * const bytes = new ReadableStream<Uint8Array>({
 *   type: "bytes",
 *   start(controller) {
 *     controller.enqueue(new Uint8Array([104, 105]));
 *     controller.close();
 *   },
 * });
 * console.log(await new Response(bytes).text()); // hi
 * ```
 */
export class ReadableByteStreamController extends ReadableController<Uint8Array> {
  readonly #stream: ByteStream;
  #source: ByteSource | undefined;
  readonly #highWaterMark: number;
  readonly #chunkSize: number | undefined;
  readonly #puller: Puller;
  #pieces: Line<Piece> = new Line();
  /** The bytes of all the pieces. */
  #total = 0;
  #fillings: Line<Filling> = new Line();
  #request: ReadableStreamBYOBRequest | null = null;
  #isStarted = false;
  #isEndAsked = false;

  constructor(stream?: ByteStream, source?: ByteSource, highWaterMark: number = 0) {
    super();
    if (stream === undefined || source === undefined) {
      throw new TypeError("Illegal constructor");
    }
    this.#stream = stream;
    this.#source = source;
    this.#highWaterMark = highWaterMark;
    this.#chunkSize = source.autoAllocateChunkSize;
    if (this.#chunkSize === 0) {
      throw invalidView("`autoAllocateChunkSize` is greater than 0");
    }
    this.#puller = new Puller(
      () => this.#isPullWanted(),
      () => promised(() => this.#source?.pull?.(this)),
      (reason) => this.fail$(reason),
    );
  }

  get [Symbol.toStringTag](): string {
    return "ReadableByteStreamController";
  }

  get byobRequest(): ReadableStreamBYOBRequest | null {
    const first = this.#fillings.first();
    if (this.#request === null && first !== undefined) {
      const { buffer, start, filled, length } = first;
      const view = new Uint8Array(buffer, start + filled, length - filled);
      this.#request = new ReadableStreamBYOBRequest(this, view);
    }
    return this.#request;
  }

  get desiredSize(): number | null {
    if (this.#stream.isReadable$) {
      return this.#highWaterMark - this.#total;
    }
    return this.#stream.isErrored$ ? null : 0;
  }

  close(): void {
    this.#check();
    if (this.#total > 0) {
      this.#isEndAsked = true;
      return;
    }
    const first = this.#fillings.first();
    if (first !== undefined && first.filled % first.width !== 0) {
      const error = invalidState("The stream ends in the middle of an element of the view");
      this.fail$(error);
      throw error;
    }
    this.#isEndAsked = true;
    this.#forgetSource();
    this.#stream.end$();
  }

  enqueue(chunk: View): void {
    checkView(chunk);
    this.#check();
    const { byteOffset, byteLength } = chunk;
    if (chunk.buffer.detached || chunk.buffer.byteLength === 0 || byteLength === 0) {
      throw invalidView("The chunk has no bytes");
    }
    const buffer = chunk.buffer.transfer();
    const first = this.#fillings.first();
    if (first !== undefined) {
      if (first.buffer.detached) {
        throw invalidState("The buffer of the request is detached");
      }
      this.#forgetRequest();
      first.buffer = first.buffer.transfer();
      if (!first.isWanted) {
        this.#keepLeft(first);
      }
    }
    if (this.#stream.isFilled$) {
      this.#addPiece(buffer, byteOffset, byteLength);
      this.#giveFilled();
    } else {
      this.#feedReader(buffer, byteOffset, byteLength);
    }
    this.#puller.ask();
  }

  error(e?: Error): void {
    this.fail$(e);
  }

  // What follows is for the streams of the library.

  start$(): void {
    const started = this.#source?.start?.(this);
    detached(this.#started(started));
  }

  get isOpen$(): boolean {
    return !this.#isEndAsked && this.#stream.isReadable$;
  }

  fail$(reason: unknown): void {
    if (this.#stream.isReadable$) {
      this.#forgetRequest();
      this.#fillings = new Line();
      this.#clear();
      this.#forgetSource();
      this.#stream.fail$(reason);
    }
  }

  override cancel$(reason: unknown): Promise<unknown> {
    this.#forgetRequest();
    this.#fillings = new Line();
    this.#clear();
    const source = this.#source;
    const done = promised(() => source?.cancel?.(reason));
    this.#forgetSource();
    return done;
  }

  override pull$(request: ReadRequest<Uint8Array>): void {
    const piece = this.#pieces.take();
    if (piece !== undefined) {
      this.#total -= piece.length;
      this.#endOrPull();
      request.chunk(new Uint8Array(piece.buffer, piece.start, piece.length));
      return;
    }
    const size = this.#chunkSize;
    if (size !== undefined) {
      let buffer: ArrayBuffer;
      try {
        buffer = new Uint8Array(size).buffer;
      } catch (error) {
        request.fail(error);
        return;
      }
      this.#fillings.add({
        buffer,
        room: size,
        start: 0,
        length: size,
        filled: 0,
        least: 1,
        width: 1,
        like: undefined,
        isWanted: true,
      });
    }
    this.#stream.wait$(request);
    this.#puller.ask();
  }

  override release$(): void {
    const first = this.#fillings.first();
    if (first !== undefined) {
      first.isWanted = false;
      const left: Line<Filling> = new Line();
      left.add(first);
      this.#fillings = left;
    }
  }

  /** Fills `view` with at least `least` of its elements, or has `request` wait. */
  fill$(view: View, least: number, request: FillRequest): void {
    const width = view.width$();
    const { byteOffset, byteLength } = view;
    let buffer: ArrayBuffer;
    try {
      buffer = view.buffer.transfer();
    } catch (error) {
      request.fail(error);
      return;
    }
    const filling: Filling = {
      buffer,
      room: buffer.byteLength,
      start: byteOffset,
      length: byteLength,
      filled: 0,
      least: least * width,
      width,
      like: view,
      isWanted: true,
    };
    if (this.#fillings.length > 0) {
      this.#fillings.add(filling);
      this.#stream.fills$.add(request);
      return;
    }
    if (!this.#stream.isReadable$) {
      request.close(view.over$(buffer, byteOffset, 0));
      return;
    }
    if (this.#total > 0) {
      if (this.#fillFrom(filling)) {
        this.#endOrPull();
        request.filled(viewOf(filling));
        return;
      }
      if (this.#isEndAsked) {
        const error = invalidState("The stream has not enough bytes for an element of the view");
        this.fail$(error);
        request.fail(error);
        return;
      }
    }
    this.#fillings.add(filling);
    this.#stream.fills$.add(request);
    this.#puller.ask();
  }

  respond$(written: number): void {
    const first = this.#firstToAnswer();
    const count = Math.trunc(written);
    if (!(count >= 0) || count > Number.MAX_SAFE_INTEGER) {
      throw invalidView(`${written} is not a number of bytes`);
    }
    if (this.#stream.isReadable$) {
      if (count === 0) {
        throw invalidView("A stream that has not ended gives at least one byte");
      }
      if (first.filled + count > first.length) {
        throw rangeError("The view has less room than the bytes written");
      }
    } else if (count !== 0) {
      throw invalidView("A stream that has ended gives no bytes");
    }
    first.buffer = first.buffer.transfer();
    this.#answer(first, count);
  }

  respondWith$(view: View): void {
    const first = this.#firstToAnswer();
    const { byteOffset, byteLength } = view;
    if (this.#stream.isReadable$) {
      if (byteLength === 0) {
        throw invalidView("A stream that has not ended gives at least one byte");
      }
    } else if (byteLength !== 0) {
      throw invalidView("A stream that has ended gives no bytes");
    }
    if (first.start + first.filled !== byteOffset) {
      throw rangeError("The view starts at another place than the one of the request");
    }
    if (first.room !== view.buffer.byteLength) {
      throw rangeError("The buffer of the view has another length than the one of the request");
    }
    if (first.filled + byteLength > first.length) {
      throw rangeError("The view is longer than the one of the request");
    }
    first.buffer = view.buffer.transfer();
    this.#answer(first, byteLength);
  }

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
    const isAwaited = this.#stream.waiting$ > 0 || this.#stream.fills$.length > 0;
    return isAwaited || this.#highWaterMark - this.#total > 0;
  }

  #check(): void {
    if (!this.isOpen$) {
      throw invalidState("The stream is closed or has an error");
    }
  }

  #firstToAnswer(): Filling {
    const first = this.#fillings.first();
    if (first === undefined) {
      throw invalidState("Nothing waits for bytes");
    }
    return first;
  }

  #forgetRequest(): void {
    this.#request?.forget$();
    this.#request = null;
  }

  #forgetSource(): void {
    this.#source = undefined;
  }

  #clear(): void {
    this.#pieces = new Line();
    this.#total = 0;
  }

  #addPiece(buffer: ArrayBuffer, start: number, length: number): void {
    this.#pieces.add({ buffer, start, length });
    this.#total += length;
  }

  /** The bytes that a reader which left had in its view stay in the stream. */
  #keepLeft(filling: Filling): void {
    if (filling.filled > 0) {
      const { start, filled } = filling;
      this.#addPiece(filling.buffer.slice(start, start + filled), 0, filled);
    }
    this.#fillings.take();
  }

  /** Gives a chunk to a reader without views. */
  #feedReader(buffer: ArrayBuffer, start: number, length: number): void {
    while (this.#stream.waiting$ > 0 && this.#total > 0) {
      const piece = this.#pieces.take();
      if (piece === undefined) {
        break;
      }
      this.#total -= piece.length;
      this.#stream.give$(new Uint8Array(piece.buffer, piece.start, piece.length));
    }
    if (this.#stream.waiting$ === 0) {
      this.#addPiece(buffer, start, length);
      return;
    }
    // The view that the stream made for this request is not needed.
    this.#fillings.take();
    this.#stream.give$(new Uint8Array(buffer, start, length));
  }

  #endOrPull(): void {
    if (this.#total === 0 && this.#isEndAsked) {
      this.#forgetSource();
      this.#stream.end$();
    } else {
      this.#puller.ask();
    }
  }

  /** Moves bytes of the pieces into `filling`, and tells whether its reader has enough. */
  #fillFrom(filling: Filling): boolean {
    const most = Math.min(this.#total, filling.length - filling.filled);
    const reached = filling.filled + most;
    const whole = reached - reached % filling.width;
    const isEnough = whole >= filling.least;
    let left = isEnough ? whole - filling.filled : most;
    while (left > 0) {
      const piece = this.#pieces.first();
      if (piece === undefined) {
        break;
      }
      const count = Math.min(left, piece.length);
      const to = new Uint8Array(filling.buffer, filling.start + filling.filled, count);
      to.set(new Uint8Array(piece.buffer, piece.start, count));
      if (count === piece.length) {
        this.#pieces.take();
      } else {
        piece.start += count;
        piece.length -= count;
      }
      this.#total -= count;
      filling.filled += count;
      left -= count;
    }
    return isEnough;
  }

  /** Gives each reader that waits its view, while there are bytes. */
  #giveFilled(): void {
    const done: Filling[] = [];
    let first = this.#fillings.first();
    while (first !== undefined && this.#total > 0 && this.#fillFrom(first)) {
      this.#fillings.take();
      done.push(first);
      first = this.#fillings.first();
    }
    for (const filling of done) {
      this.#give(filling);
    }
  }

  /** Gives `filling` to who waits for it. */
  #give(filling: Filling): void {
    const isEnded = !this.#stream.isReadable$;
    if (filling.like === undefined) {
      this.#stream.give$(new Uint8Array(filling.buffer, filling.start, filling.filled));
      return;
    }
    const request = this.#stream.fills$.take();
    if (isEnded) {
      request?.close(viewOf(filling));
    } else {
      request?.filled(viewOf(filling));
    }
  }

  #answer(first: Filling, count: number): void {
    this.#forgetRequest();
    if (this.#stream.isReadable$) {
      this.#answerWithBytes(first, count);
    } else {
      this.#answerEnded(first);
    }
    this.#puller.ask();
  }

  #answerEnded(first: Filling): void {
    if (!first.isWanted) {
      this.#fillings.take();
    }
    if (this.#stream.isFilled$) {
      while (this.#stream.fills$.length > 0) {
        const filling = this.#fillings.take();
        if (filling === undefined) {
          break;
        }
        this.#give(filling);
      }
    }
  }

  #answerWithBytes(first: Filling, count: number): void {
    first.filled += count;
    if (!first.isWanted) {
      this.#keepLeft(first);
      this.#giveFilled();
      return;
    }
    if (first.filled < first.least) {
      // The next answer goes on with the same view.
      return;
    }
    this.#fillings.take();
    const extra = first.filled % first.width;
    if (extra > 0) {
      const end = first.start + first.filled;
      this.#addPiece(first.buffer.slice(end - extra, end), 0, extra);
    }
    first.filled -= extra;
    const more: Filling[] = [];
    let next = this.#fillings.first();
    while (next !== undefined && this.#total > 0 && this.#fillFrom(next)) {
      this.#fillings.take();
      more.push(next);
      next = this.#fillings.first();
    }
    this.#give(first);
    for (const filling of more) {
      this.#give(filling);
    }
  }
}

/** What `filling` has, in the class of the view that its reader gave. */
function viewOf(filling: Filling): View {
  const { buffer, start, filled, like } = filling;
  const given = buffer.transfer();
  return like === undefined
    ? new Uint8Array(given, start, filled)
    : like.over$(given, start, filled);
}
