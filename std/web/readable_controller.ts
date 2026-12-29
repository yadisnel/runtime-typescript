// What a readable stream and its two kinds of controller ask of each other (021 FR-005).
import { detached } from "../lang/native.ts";

/** Where a reader waits for one chunk. */
export interface ReadRequest<R> {
  chunk(value: R): void;
  close(): void;
  fail(reason: unknown): void;
}

/** What the controller of a stream does for it. `R` is what the stream gives. */
export abstract class ReadableController<R> {
  /** Nobody wants more chunks. */
  abstract cancel$(reason: unknown): Promise<unknown>;
  /** Gives the next chunk to `request`, or has it wait. */
  abstract pull$(request: ReadRequest<R>): void;
  /** The reader leaves the stream. */
  abstract release$(): void;
}

/** What a controller tells its stream. */
export interface ControlledStream<R> {
  readonly isErrored$: boolean;
  readonly isReadable$: boolean;
  /** How many requests for a chunk wait. */
  readonly waiting$: number;
  wait$(request: ReadRequest<R>): void;
  /** Gives a chunk to the request that waits since longest ago. */
  give$(chunk: R): void;
  end$(): void;
  fail$(reason: unknown): void;
}

/** Asks a source of the program for chunks, one call of its `pull` after another. */
export class Puller {
  #isPulling = false;
  #isAskedAgain = false;

  /** `pull` gives what the source does, and `isWanted` tells whether the stream has room for more. */
  constructor(
    private readonly isWanted: () => boolean,
    private readonly pull: () => Promise<unknown>,
    private readonly fail: (reason: unknown) => void,
  ) {}

  ask(): void {
    if (!this.isWanted()) {
      return;
    }
    if (this.#isPulling) {
      this.#isAskedAgain = true;
      return;
    }
    this.#isPulling = true;
    detached(this.#run(this.pull()));
  }

  async #run(pulled: Promise<unknown>): Promise<void> {
    try {
      await pulled;
    } catch (error) {
      this.fail(error);
      return;
    }
    this.#isPulling = false;
    if (this.#isAskedAgain) {
      this.#isAskedAgain = false;
      this.ask();
    }
  }
}
