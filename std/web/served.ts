// A request that the server has received: what the program asks the server about it. Its operations are those of
// `crates/rt-std-http`, whose `request.rs` has the same numbers and says what each one takes.
import { Call } from "../lang/calls.ts";
import { error as report } from "../lang/console.ts";
import { retyped } from "../lang/native.ts";
import type { Uint8Array } from "../lang/typed_arrays.ts";
import { AbortSignal as Signal } from "./abort.ts";
import { Body, chunkOf } from "./body.ts";
import { bytesFrom, done, withBytes } from "./call_bytes.ts";
import { errorOf, invalidPath } from "./fs_error.ts";
import { isClientLeft, LEFT_BY_CLIENT, leftError } from "./left.ts";
import { numberOf, requestModule, requestPart, wholeOf } from "./native.ts";
import { ReadableStream, type ReadableStreamDefaultReader } from "./readable.ts";
import { type ReadableByteStreamController } from "./readable_bytes.ts";
import { ReceivedBody } from "./received_body.ts";
import { unattended } from "./unattended.ts";

const LIMIT: i64 = 0;
const HOLD: i64 = 1;
const RELEASE: i64 = 2;
const LEFT: i64 = 3;
const WATCH: i64 = 4;
const CORES: i64 = 5;
const FILE: i64 = 6;
const READ: i64 = 7;
const BYTES: i64 = 8;
const STREAM: i64 = 9;
const WRITE: i64 = 10;
const FINISH: i64 = 11;
const LOG: i64 = 19;
const ROUTE: i64 = 20;
const DRAIN: i64 = 24;
const HINT: i64 = 33;
/** The number of a request that is of no server. */
const NONE = 0;
/** The places of what the server says of a file. */
const LENGTH: i64 = 1;
const TAG: i64 = 0;
const MODIFIED: i64 = 1;
const TYPE: i64 = 2;
const NUL = "\0";
/** The nonce among the parts of a request. */
const NONCE = 4;
/** The id of its trace among them. */
const TRACE = 5;

/** Runs an operation with a file. Whoever asks for it ends the call. */
async function opened(call: Call): Promise<Call> {
  await call.start();
  if (call.hasFailed) {
    const error = errorOf(call);
    call.end();
    throw error;
  }
  return call;
}

/** A file that is the body of an answer, and what the headers say of it. */
interface ServedFile {
  readonly body: Body;
  readonly tag: string;
  readonly modified: string;
  readonly type: string;
}

function abort(signal: Signal, left: i64): void {
  const reason = leftError(left);
  if (reason !== undefined) {
    signal.abort$(reason);
  }
}

/** Waits for all of `works`, which may leave more of them. */
async function ended(works: readonly Promise<void>[]): Promise<void> {
  for (let waited = 0; waited < works.length;) {
    const some = works.slice(waited);
    waited = works.length;
    await Promise.all(some);
  }
}

/** Waits for `work`. Whoever made it has its error. */
async function settled(work: Promise<unknown>): Promise<void> {
  await Promise.allSettled([work]);
}

/** One of the requests of the server, or 0 for one that the program has made, about which nobody has anything to say. */
export class Served {
  readonly #id: number;
  #signal: Signal | undefined = undefined;
  readonly body: ReceivedBody;
  /** What goes on by itself. None of them fails. */
  readonly #works: Promise<void>[] = [];
  /** The parts of its page that may end after nobody reads it. Only a test waits for them. */
  readonly #parts: Promise<void>[] = [];
  /** Who is told of the errors that come after the answer has begun, besides the log. */
  onFailure: ((error: unknown) => void) | undefined;
  /** Ends the body of its answer in a test, while nobody has read it whole. */
  cut: (() => Promise<void>) | undefined = undefined;
  /** The status of its answer; 0 until it has one. */
  status: number = 0;
  /** The error that ended it, when its answer says that the server failed. */
  failure: Error | undefined = undefined;

  constructor(id: number) {
    this.#id = id;
    this.body = new ReceivedBody(id);
  }

  /** A call about the request. */
  call(operation: i64): Call {
    return new Call(requestModule(), operation).number(wholeOf(this.#id));
  }

  /** The nonce of its scripts; empty outside the server. */
  nonce(): string {
    return requestPart(this.#id, NONCE);
  }

  /** The id of the trace that it belongs to; empty outside the server. */
  trace(): string {
    return requestPart(this.#id, TRACE);
  }

  /** Gives its line in the log the level with a number; one below zero leaves it without a line. */
  log(level: number): void {
    done(this.call(LOG).number(wholeOf(level)));
  }

  /** Says the pattern of its route to the log. */
  route(pattern: string): void {
    if (this.#id !== NONE) {
      done(this.call(ROUTE).text(pattern));
    }
  }

  /**
   * Tells its client what the page needs, before the answer: each text is the value of a `Link`. It goes if the program has
   * to wait before it answers.
   */
  hint(links: readonly string[]): void {
    if (this.#id === NONE || links.length === 0) {
      return;
    }
    const call = this.call(HINT);
    for (const link of links) {
      call.text(link);
    }
    done(call);
  }

  /** Gives it so many milliseconds from when it came. */
  limit(millis: i64): void {
    done(this.call(LIMIT).number(millis));
  }

  /** How many cores answer the requests of the program. */
  cores(): number {
    return numberOf(done(this.call(CORES)));
  }

  /** Calls `f` when the server begins to end, if the request is still there. */
  onDrain(f: () => void): void {
    if (this.#id !== NONE) {
      unattended(this.#drained(f));
    }
  }

  async #drained(f: () => void): Promise<void> {
    const call = this.call(DRAIN);
    await call.start();
    const isEnding = call.numberAt(0) === 1;
    call.end();
    if (isEnding) {
      f();
    }
  }

  /** Keeps it after its answer until `work` ends. */
  keep(work: Promise<unknown>): void {
    this.#works.push(this.#hold(work));
  }

  /** Waits for what goes on after its answer. */
  async rest(): Promise<void> {
    await ended(this.#works);
  }

  /** Remembers a part of its page that waits, for the test that made the request. */
  part(content: Promise<unknown>): void {
    if (this.#id === NONE) {
      this.#parts.push(settled(content));
    }
  }

  /** Whether its page had parts that waited. */
  hasParts(): boolean {
    return this.#parts.length > 0;
  }

  /** Waits for the parts of its page, whether somebody reads them or not. */
  async page(): Promise<void> {
    await ended(this.#parts);
  }

  /** Says that the client of a test has left. */
  abandon(): void {
    abort(retyped<AbortSignal, Signal>(this.signal()), LEFT_BY_CLIENT);
  }

  #failed(error: unknown): void {
    if (isClientLeft(error)) {
      return;
    }
    report(error);
    this.onFailure?.(error);
  }

  /** Tells of an error whose answer the program gives. */
  fail(error: Error): void {
    this.failure = error;
    this.#failed(error);
  }

  async #hold(work: Promise<unknown>): Promise<void> {
    done(this.call(HOLD));
    try {
      await work;
    } catch (error) {
      this.#failed(error);
    } finally {
      done(this.call(RELEASE));
    }
  }

  /** Opens the file at `path`, which the server sends without giving its bytes to the program. */
  async file(path: string): Promise<ServedFile> {
    if (path === "" || path.includes(NUL)) {
      throw invalidPath();
    }
    const call = await opened(this.call(FILE).text(path));
    const place = call.numberAt(0);
    const length = call.numberAt(LENGTH);
    const body = this.#id === NONE
      ? new Body(bytesFrom(call, length))
      : new Body(null, undefined, {
          place: Number(place),
          length: Number(length),
          open: () => this.#contentOf(place),
        });
    const file = {
      body,
      tag: call.textAt(TAG),
      modified: call.textAt(MODIFIED),
      type: call.textAt(TYPE),
    };
    call.end();
    return file;
  }

  /** The bytes of the file at `place`, for a program that reads its own answer. */
  #contentOf(place: i64): ReadableStream<Uint8Array> {
    let first: i64 = 0;
    return new ReadableStream<Uint8Array>({
      type: "bytes",
      pull: async (given) => {
        const controller: ReadableByteStreamController = retyped(given);
        const call = await opened(this.call(READ).number(place).number(first));
        const length = call.numberAt(0);
        const chunk = bytesFrom(call, length);
        call.end();
        first += length;
        if (length === 0) {
          controller.close();
          controller.byobRequest?.respond(0);
        } else {
          controller.enqueue(chunk);
        }
      },
    });
  }

  /** Leaves `bytes` for its answer, and gives their place. */
  leave(bytes: Uint8Array): i64 {
    return done(withBytes(this.call(BYTES), bytes));
  }

  /** Begins a body in chunks, and gives its place. `send` or `skip` ends it. */
  begin(): i64 {
    return done(this.call(STREAM));
  }

  /**
   * Gives the client what `reader` reads, as fast as the client takes it. An error of the program goes to the log, and the
   * client sees that the body is not whole.
   */
  async send(place: i64, reader: ReadableStreamDefaultReader<Uint8Array>): Promise<void> {
    const signal = retyped<AbortSignal, Signal>(this.signal());
    // A source may wait for long, as one of events does: it knows at once that the client has left.
    const forget = signal.onAbort$(() => {
      this.#works.push(this.#stop(reader));
    });
    let isWhole = false;
    let failure: unknown = undefined;
    try {
      let result = await reader.read();
      while (!result.done && await this.#write(place, chunkOf(result.value))) {
        result = await reader.read();
      }
      isWhole = result.done;
    } catch (error) {
      failure = error;
      this.#failed(error);
    }
    forget();
    if (!isWhole) {
      await this.#stop(reader, failure);
    }
    this.#finish(place, isWhole);
  }

  /** Ends the body of an answer that has none, as that of a `HEAD`, without reading its source. */
  async skip(place: i64, reader: ReadableStreamDefaultReader<Uint8Array>): Promise<void> {
    await this.#stop(reader);
    this.#finish(place, true);
  }

  /**
   * Tells the source of `reader` that nobody reads it. A stream that has failed gives its error again, which is `known` and
   * goes to the log once.
   */
  async #stop(reader: ReadableStreamDefaultReader<Uint8Array>, known: unknown = undefined): Promise<
    void
  > {
    try {
      await reader.cancel();
    } catch (error) {
      if (error !== known) {
        this.#failed(error);
      }
    }
  }

  #finish(place: i64, isWhole: boolean): void {
    done(this.call(FINISH).number(place).flag(isWhole));
  }

  /** Gives the client a chunk once it has the one before; whether it takes it. */
  async #write(place: i64, chunk: Uint8Array): Promise<boolean> {
    const call = withBytes(this.call(WRITE).number(place), chunk);
    await call.start();
    const isTaken = call.numberAt(0) === 1;
    call.end();
    return isTaken;
  }

  /** The signal that is aborted when nobody waits for it. */
  signal(): AbortSignal {
    let signal = this.#signal;
    if (signal === undefined) {
      signal = Signal.new$();
      this.#signal = signal;
      abort(signal, done(this.call(LEFT)));
      if (!signal.aborted) {
        this.#works.push(this.#watch(signal));
      }
    }
    return retyped<Signal, AbortSignal>(signal);
  }

  async #watch(signal: Signal): Promise<void> {
    const call = this.call(WATCH);
    await call.start();
    const left = call.numberAt(0);
    call.end();
    abort(signal, left);
  }
}
