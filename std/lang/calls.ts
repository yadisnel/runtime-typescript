// The calls of the modules of the library to their crates (010 `contracts/api-rt-abi-calls.md`).
import {
  callBytes,
  callCancel,
  callEnd,
  callFailed,
  callNew,
  callNow,
  callNumber,
  callPutBytes,
  callPutNumber,
  callPutText,
  callStart,
  callText,
  callTexts,
  type Handle,
} from "./native.ts";

/** Some bytes of an array, from `start` on. */
interface Part {
  readonly bytes: Handle;
  readonly start: i64;
  readonly length: i64;
}

/**
 * A call of an operation: its arguments go in order, then it runs, and then its answer is read. Whoever makes a call ends
 * it, also when it fails.
 */
export class Call {
  readonly #id: i64;

  constructor(module: i64, operation: i64) {
    this.#id = callNew(module, operation);
  }

  number(value: i64): this {
    callPutNumber(this.#id, value);
    return this;
  }

  flag(value: boolean): this {
    callPutNumber(this.#id, value ? 1 : 0);
    return this;
  }

  text(value: string): this {
    callPutText(this.#id, value);
    return this;
  }

  /** Adds a copy of the bytes. */
  bytes(part: Part): this {
    callPutBytes(this.#id, part.bytes, part.start, part.start + part.length);
    return this;
  }

  /** Runs the operation; settled when it ends, well or not. */
  start(): Promise<void> {
    return callStart(this.#id);
  }

  /** Runs an operation that never waits. */
  now(): void {
    callNow(this.#id);
  }

  /** Stops the operation: the call ends as a failed one with an empty answer. */
  cancel(): void {
    callCancel(this.#id);
  }

  get hasFailed(): boolean {
    return callFailed(this.#id);
  }

  /** The integer at `place` in the answer, 0 when there is none. */
  numberAt(place: i64): i64 {
    return callNumber(this.#id, place);
  }

  /** The text at `place` in the answer, empty when there is none. */
  textAt(place: i64): string {
    return callText(this.#id, place);
  }

  texts(): string[] {
    return callTexts(this.#id);
  }

  /** The bytes at `place` in the answer, which gives them once. */
  bytesAt(place: i64): Handle {
    return callBytes(this.#id, place);
  }

  end(): void {
    callEnd(this.#id);
  }
}
