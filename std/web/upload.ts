// The body of a request of `fetch` that is a stream, on its way to the server. The program makes a chunk when the
// connection has taken the one before, so a body of any size takes the memory of a few chunks.
import type { Uint8Array } from "../lang/typed_arrays.ts";
import { AbortController, AbortSignal } from "./abort.ts";
import { type Body, chunkOf } from "./body.ts";
import { done, withBytes } from "./call_bytes.ts";
import { failure } from "./fetch.ts";
import {
  answered,
  clientCall,
  END_UPLOAD,
  LEAVE_UPLOAD,
  OPEN_UPLOAD,
  SEND_PART,
} from "./network_call.ts";
import type { ReadableStreamDefaultReader } from "./readable.ts";
import { silence } from "./stream_parts.ts";

export class Upload {
  /** The number that the request has for its body. */
  readonly id: i64 = done(clientCall(OPEN_UPLOAD));
  /** Ends the request and its answer: the one of the program, or an error of the body. */
  readonly signal: AbortSignal;
  readonly #failed = new AbortController();
  readonly #reader: ReadableStreamDefaultReader<Uint8Array>;
  readonly #forget: () => void;
  #isOver = false;

  constructor(body: Body, signal: AbortSignal) {
    this.#reader = body.reader();
    this.signal = AbortSignal.any([signal, this.#failed.signal]);
    this.#forget = signal.onAbort$(() => this.stop(signal.reason));
    silence(this.#run());
  }

  /** Nobody takes more of the body: the program knows it by the cancellation of its stream. */
  stop(reason?: Error): void {
    if (this.#isOver) {
      return;
    }
    this.#end();
    this.#leave();
    silence(this.#reader.cancel(reason));
  }

  #end(): void {
    this.#isOver = true;
    this.#forget();
  }

  #leave(): void {
    done(clientCall(LEAVE_UPLOAD).number(this.id));
  }

  async #run(): Promise<void> {
    try {
      await this.#send();
    } catch (error) {
      if (!this.#isOver) {
        const cause = error instanceof Error ? error : undefined;
        this.stop(cause);
        this.#failed.abort(failure("The body of the request is not whole", cause));
      }
    }
  }

  async #send(): Promise<void> {
    let result = await this.#reader.read();
    while (!result.done) {
      const isTaken = await this.#give(chunkOf(result.value));
      if (this.#isOver) {
        // The runtime had the body back only now.
        this.#leave();
        return;
      }
      if (!isTaken) {
        this.stop();
        return;
      }
      result = await this.#reader.read();
    }
    if (!this.#isOver) {
      (await answered(clientCall(END_UPLOAD).number(this.id), this.signal)).end();
      this.#end();
    }
  }

  /** Sends a chunk, and says whether the server takes more. */
  async #give(chunk: Uint8Array): Promise<boolean> {
    const call = await answered(
      withBytes(clientCall(SEND_PART).number(this.id), chunk),
      this.signal,
    );
    const isTaken = call.numberAt(0) !== 0;
    call.end();
    return isTaken;
  }
}
