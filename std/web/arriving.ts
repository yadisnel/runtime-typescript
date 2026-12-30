// The stream of a body that comes from a server a part at a time, for `fetch` and `rt:http`.
import { retyped } from "../lang/native.ts";
import type { Uint8Array } from "../lang/typed_arrays.ts";
import type { AbortSignal } from "./abort.ts";
import { ReadableStream } from "./readable.ts";
import { type ReadableByteStreamController } from "./readable_bytes.ts";

/** Where a body comes from. */
export interface Arrival {
  /** Gives the next bytes, none at the end. */
  part(): Promise<Uint8Array>;
  /** Lets the rest go, which closes its connection. */
  leave(): void;
}

/** The body of `arrival` as it comes. A program that does not want the rest cancels it. */
export function streamOf(arrival: Arrival, signal: AbortSignal | undefined): ReadableStream<
  Uint8Array
> {
  let isOver = false;
  let forget: (() => void) | undefined;
  const end = (): void => {
    isOver = true;
    forget?.();
  };
  const leave = (): void => {
    if (!isOver) {
      end();
      arrival.leave();
    }
  };
  return new ReadableStream<Uint8Array>({
    type: "bytes",
    start: (given) => {
      // The program may be reading no part when its signal is aborted.
      forget = signal?.onAbort$(() => {
        leave();
        given.error(signal.reason);
      });
    },
    pull: async (given) => {
      const controller: ReadableByteStreamController = retyped(given);
      let part: Uint8Array;
      try {
        part = await arrival.part();
      } catch (error) {
        leave();
        throw error;
      }
      if (part.length === 0) {
        end();
        controller.close();
        controller.byobRequest?.respond(0);
      } else {
        controller.enqueue(part);
      }
    },
    cancel: leave,
  });
}
