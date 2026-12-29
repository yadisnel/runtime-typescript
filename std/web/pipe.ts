// `pipeTo` and `pipeThrough` (021 FR-005): each chunk of a stream goes to another, which says when it has room.
import { detached, fulfilPromise, pendingPromise, rejectPromise } from "../lang/native.ts";
import type { AbortSignal } from "./abort.ts";
import {
  ReadableStreamDefaultReader,
  type ReadableStream,
  type StreamPipeOptions,
} from "./readable.ts";
import type { ReadRequest } from "./readable_controller.ts";
import { endsWell, fulfilled, invalidState, quiet } from "./stream_parts.ts";
import { type WritableStream, WritableStreamDefaultWriter } from "./writable.ts";

/** Something to do when the pipe ends. */
type Action = () => Promise<void>;

/** The request for the next chunk, which goes to the writer as it comes. */
class Passing<T> implements ReadRequest<T> {
  readonly promise: Promise<boolean> = pendingPromise();

  constructor(private readonly write: (chunk: T) => void) {}

  chunk(value: T): void {
    this.write(value);
    fulfilPromise(this.promise, true);
  }

  close(): void {
    fulfilPromise(this.promise, false);
  }

  /** The end of the stream with an error is known by the promise of its reader. */
  fail(): void {
    fulfilPromise(this.promise, false);
  }
}

export class Pipe<T> {
  readonly #reader: ReadableStreamDefaultReader<T>;
  readonly #writer: WritableStreamDefaultWriter<T>;
  readonly #promise: Promise<void> = pendingPromise();
  /** The last chunk given to the writer. */
  #write: Promise<void> = fulfilled();
  #isEnding = false;
  #forgetSignal: (() => void) | undefined = undefined;

  constructor(
    private readonly source: ReadableStream<T>,
    private readonly destination: WritableStream<T>,
    private readonly options: StreamPipeOptions,
  ) {
    this.#reader = new ReadableStreamDefaultReader(source);
    this.#writer = new WritableStreamDefaultWriter(destination);
    source.disturb$();
  }

  run(): Promise<void> {
    const { signal } = this.options;
    if (signal !== undefined) {
      if (signal.aborted) {
        this.#abort(signal);
        return this.#promise;
      }
      this.#forgetSignal = signal.onAbort$(() => this.#abort(signal));
    }
    this.#watch();
    detached(this.#go());
    return this.#promise;
  }

  async #go(): Promise<void> {
    while (!this.#isEnding) {
      try {
        await this.#writer.ready;
      } catch {
        // The promise `closed` of the writer tells of its error.
        return;
      }
      if (this.#isEnding) {
        return;
      }
      const passing = new Passing<T>((chunk) => {
        this.#write = quiet(this.#writer.write(chunk));
      });
      this.source.read$(passing);
      if (!await passing.promise) {
        return;
      }
    }
  }

  /** Ends the pipe when one of the streams ends, now or later. */
  #watch(): void {
    const { source, destination } = this;
    if (source.isErrored$) {
      this.#sourceFailed(source.error$);
    } else {
      detached(this.#whenSourceEnds());
    }
    if (destination.isErrored$) {
      this.#destinationFailed(destination.error$);
    } else {
      detached(this.#whenDestinationFails());
    }
    if (source.isClosed$) {
      this.#sourceEnded();
    }
    if (destination.isClosing$ || destination.isClosed$) {
      this.#destinationFailed(invalidState("The stream to write is closing or closed"));
    }
  }

  async #whenSourceEnds(): Promise<void> {
    try {
      await this.#reader.closed;
    } catch (error) {
      this.#sourceFailed(error);
      return;
    }
    this.#sourceEnded();
  }

  async #whenDestinationFails(): Promise<void> {
    try {
      await this.#writer.closed;
    } catch (error) {
      this.#destinationFailed(error);
    }
  }

  #sourceFailed(error: unknown): void {
    const { destination } = this;
    const action = this.options.preventAbort === true ? undefined : () => destination.abort$(error);
    this.#end(action, true, error);
  }

  #destinationFailed(error: unknown): void {
    const { source } = this;
    const action = this.options.preventCancel === true ? undefined : () => source.cancel$(error);
    this.#end(action, true, error);
  }

  #sourceEnded(): void {
    const { destination } = this;
    const close = (): Promise<void> => {
      if (destination.isClosing$ || destination.isClosed$) {
        return fulfilled();
      }
      return destination.isErrored$ ? Promise.reject(destination.error$) : destination.close$();
    };
    this.#end(this.options.preventClose === true ? undefined : close, false, undefined);
  }

  #abort(signal: AbortSignal): void {
    const { source, destination } = this;
    const error = signal.reason;
    const actions: Action[] = [];
    if (this.options.preventAbort !== true) {
      actions.push(() => destination.isWritable$ ? destination.abort$(error) : fulfilled());
    }
    if (this.options.preventCancel !== true) {
      actions.push(() => source.isReadable$ ? source.cancel$(error) : fulfilled());
    }
    const all = async (): Promise<void> => {
      await Promise.all(actions.map((action) => action()));
    };
    this.#end(all, true, error);
  }

  /** Ends the pipe once: `action` first, when there is one, after the chunks that the writer has. */
  #end(action: Action | undefined, isError: boolean, error: unknown): void {
    if (!this.#isEnding) {
      this.#isEnding = true;
      detached(this.#finish(action, isError, error));
    }
  }

  async #finish(action: Action | undefined, isError: boolean, error: unknown): Promise<void> {
    if (this.destination.isWritable$ && !this.destination.isClosing$) {
      let last: Promise<void> | undefined = undefined;
      while (last !== this.#write) {
        last = this.#write;
        await endsWell(last);
      }
    }
    try {
      await action?.();
    } catch (failure) {
      this.#settle(true, failure);
      return;
    }
    this.#settle(isError, error);
  }

  #settle(isError: boolean, error: unknown): void {
    this.#writer.releaseLock();
    this.#reader.releaseLock();
    this.#forgetSignal?.();
    if (isError) {
      rejectPromise(this.#promise, error);
    } else {
      fulfilPromise(this.#promise, undefined);
    }
  }
}
