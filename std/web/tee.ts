// `tee` of `ReadableStream` (021 FR-005): two streams with the chunks of one, which is read as the one that asks first
// needs.
import type { View } from "../lang/array_buffer.ts";
import {
  detached,
  elementAt,
  fulfilPromise,
  pendingPromise,
  rejectPromise,
  retyped,
} from "../lang/native.ts";
import { Uint8Array } from "../lang/typed_arrays.ts";
import {
  ReadableStream,
  ReadableStreamBYOBReader,
  ReadableStreamDefaultReader,
} from "./readable.ts";
import type { FillRequest, ReadableByteStreamController } from "./readable_bytes.ts";
import type { ReadRequest } from "./readable_controller.ts";
import type { ReadableStreamDefaultController } from "./readable_default.ts";

/** The two ends of a tee: the stream is cancelled when both are. */
class Ends<R> {
  readonly cancelled: Promise<void> = pendingPromise();
  #reasons: [unknown, unknown] = [undefined, undefined];
  #isFirstGone = false;
  #isSecondGone = false;

  constructor(private readonly stream: ReadableStream<R>) {}

  isGone(isSecond: boolean): boolean {
    return isSecond ? this.#isSecondGone : this.#isFirstGone;
  }

  get areGone(): boolean {
    return this.#isFirstGone && this.#isSecondGone;
  }

  leave(isSecond: boolean, reason: unknown): Promise<void> {
    if (isSecond) {
      this.#isSecondGone = true;
      this.#reasons = [this.#reasons[0], reason];
    } else {
      this.#isFirstGone = true;
      this.#reasons = [reason, this.#reasons[1]];
    }
    if (this.areGone) {
      detached(this.#cancel());
    }
    return this.cancelled;
  }

  /** Nothing is left to cancel. */
  finish(): void {
    if (!this.areGone) {
      fulfilPromise(this.cancelled, undefined);
    }
  }

  async #cancel(): Promise<void> {
    try {
      await this.stream.cancel$(this.#reasons);
      fulfilPromise(this.cancelled, undefined);
    } catch (error) {
      rejectPromise(this.cancelled, error);
    }
  }
}

class ChunkTee<R> implements ReadRequest<R> {
  readonly #reader: ReadableStreamDefaultReader<R>;
  readonly #ends: Ends<R>;
  readonly #controllers: ReadableStreamDefaultController<R>[] = [];
  #isReading = false;
  #isAskedAgain = false;

  constructor(private readonly stream: ReadableStream<R>) {
    this.#reader = new ReadableStreamDefaultReader(stream);
    this.#ends = new Ends(stream);
  }

  parts(): [ReadableStream<R>, ReadableStream<R>] {
    const parts: [ReadableStream<R>, ReadableStream<R>] = [this.#part(false), this.#part(true)];
    detached(this.#watch());
    return parts;
  }

  #part(isSecond: boolean): ReadableStream<R> {
    return new ReadableStream<R>({
      start: (controller) => {
        const own: ReadableStreamDefaultController<R> = retyped(controller);
        this.#controllers.push(own);
      },
      pull: () => this.#pull(),
      cancel: (reason) => this.#ends.leave(isSecond, reason),
    });
  }

  #pull(): void {
    if (this.#isReading) {
      this.#isAskedAgain = true;
      return;
    }
    this.#isReading = true;
    this.stream.read$(this);
  }

  chunk(value: R): void {
    // The end or the error of the stream reaches the readers before the chunk that came with it if this did not wait.
    queueMicrotask(() => {
      this.#isAskedAgain = false;
      this.#each((controller) => controller.enqueue(value));
      this.#isReading = false;
      if (this.#isAskedAgain) {
        this.#pull();
      }
    });
  }

  close(): void {
    this.#isReading = false;
    this.#each((controller) => controller.close());
    this.#ends.finish();
  }

  fail(): void {
    this.#isReading = false;
  }

  /** Does something with the controller of each part that is in use. */
  #each(run: (controller: ReadableStreamDefaultController<R>) => void): void {
    this.#controllers.forEach((controller, at) => {
      if (!this.#ends.isGone(at === 1)) {
        run(controller);
      }
    });
  }

  async #watch(): Promise<void> {
    try {
      await this.#reader.closed;
    } catch (error) {
      this.#controllers.forEach((controller) => controller.fail$(error));
      this.#ends.finish();
    }
  }
}

export function teeChunks<R>(stream: ReadableStream<R>): [ReadableStream<R>, ReadableStream<R>] {
  return new ChunkTee(stream).parts();
}

/** One part of a tee of bytes. */
class BytePart {
  isAskedAgain = false;

  constructor(readonly controller: ReadableByteStreamController, readonly isSecond: boolean) {}
}

class ByteTee {
  readonly #ends: Ends<Uint8Array>;
  #reader: ReadableStreamDefaultReader<Uint8Array> | undefined = undefined;
  #filler: ReadableStreamBYOBReader | undefined = undefined;
  readonly #parts: BytePart[] = [];
  #isReading = false;

  constructor(private readonly stream: ReadableStream<Uint8Array>) {
    this.#ends = new Ends(stream);
    this.#readChunks();
  }

  streams(): [ReadableStream<Uint8Array>, ReadableStream<Uint8Array>] {
    return [this.#stream(false), this.#stream(true)];
  }

  #stream(isSecond: boolean): ReadableStream<Uint8Array> {
    return new ReadableStream<Uint8Array>({
      type: "bytes",
      start: (controller) => {
        const own: ReadableByteStreamController = retyped(controller);
        this.#parts.push(new BytePart(own, isSecond));
      },
      pull: () => this.#pull(isSecond),
      cancel: (reason) => this.#ends.leave(isSecond, reason),
    });
  }

  /** Has the stream read with a reader without views. */
  #readChunks(): void {
    if (this.#reader !== undefined) {
      return;
    }
    this.#filler?.releaseLock();
    this.#filler = undefined;
    const reader = new ReadableStreamDefaultReader(this.stream);
    this.#reader = reader;
    detached(this.#watch(reader.closed, () => this.#reader === reader));
  }

  /** Has it read with a reader that gives views. */
  #readFills(): void {
    if (this.#filler !== undefined) {
      return;
    }
    this.#reader?.releaseLock();
    this.#reader = undefined;
    const reader = new ReadableStreamBYOBReader(this.stream);
    this.#filler = reader;
    detached(this.#watch(reader.closed, () => this.#filler === reader));
  }

  async #watch(closed: Promise<void>, isInUse: () => boolean): Promise<void> {
    try {
      await closed;
    } catch (error) {
      if (isInUse()) {
        this.#parts.forEach((part) => part.controller.fail$(error));
        this.#ends.finish();
      }
    }
  }

  #pull(isSecond: boolean): void {
    const part = this.#partOf(isSecond);
    if (this.#isReading) {
      part.isAskedAgain = true;
      return;
    }
    this.#isReading = true;
    const view = part.controller.byobRequest?.view ?? null;
    if (view === null) {
      this.#readChunks();
      this.stream.read$({
        chunk: (value) => this.#later(() => this.#gotChunk(value)),
        close: () => this.#ended(undefined, undefined),
        fail: () => this.#stopped(),
      });
      return;
    }
    this.#readFills();
    const request: FillRequest = {
      filled: (filled) => this.#later(() => this.#gotFilled(filled, part)),
      close: (filled) => this.#ended(filled, part),
      fail: () => this.#stopped(),
    };
    this.stream.fill$(view, 1, request);
  }

  #partOf(isSecond: boolean): BytePart {
    return elementAt(this.#parts, isSecond ? 1 : 0);
  }

  #stopped(): void {
    this.#isReading = false;
  }

  /** Does `give` after the errors that came with the chunk, and reads again when somebody asked. */
  #later(give: () => void): void {
    queueMicrotask(() => {
      this.#parts.forEach((part) => {
        part.isAskedAgain = false;
      });
      give();
      this.#isReading = false;
      const asked = this.#parts.find((part) => part.isAskedAgain);
      if (asked !== undefined) {
        this.#pull(asked.isSecond);
      }
    });
  }

  #gotChunk(value: Uint8Array): void {
    const live = this.#live();
    // Each part has its own memory, which it gives away with the chunk.
    const copies = live.map((_, at) => at === 0 ? value : value.slice());
    live.forEach((part, at) => part.controller.enqueue(elementAt(copies, at)));
  }

  #gotFilled(filled: View, asked: BytePart): void {
    const { buffer, byteOffset, byteLength } = filled;
    const other = this.#partOf(!asked.isSecond);
    const isOtherLive = !this.#ends.isGone(other.isSecond);
    const copy = isOtherLive ? new Uint8Array(buffer, byteOffset, byteLength).slice() : undefined;
    if (!this.#ends.isGone(asked.isSecond)) {
      asked.controller.respondWith$(filled);
    }
    if (copy !== undefined) {
      other.controller.enqueue(copy);
    }
  }

  #live(): BytePart[] {
    return this.#parts.filter((part) => !this.#ends.isGone(part.isSecond));
  }

  /** The stream ended; `filled` is the view of `asked`, whose memory goes back. */
  #ended(filled: View | undefined, asked: BytePart | undefined): void {
    this.#isReading = false;
    for (const part of this.#live()) {
      part.controller.close();
      if (part === asked && filled !== undefined) {
        part.controller.respondWith$(filled);
      } else if (part !== asked && part.controller.byobRequest !== null) {
        part.controller.respond$(0);
      }
    }
    this.#ends.finish();
  }
}

export function teeBytes(stream: ReadableStream<Uint8Array>): [
  ReadableStream<Uint8Array>,
  ReadableStream<Uint8Array>,
] {
  return new ByteTee(stream).streams();
}
