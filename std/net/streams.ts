// The streams of a connection (032 FR-002).

import { retyped } from "../lang/native.ts";
import type { Wire } from "./wire.ts";

/** What arrives. Nothing is read until somebody asks for it, so a `read` before that loses no bytes. */
export function readableOf(wire: Wire): ReadableStream<Uint8Array> {
  return new ReadableStream<Uint8Array>(
    {
      pull: async (controller) => {
        const data = await wire.read();
        if (data === null) {
          controller.close();
          return;
        }
        // Nobody else has these bytes.
        controller.enqueue(retyped<Readonly<Uint8Array>, Uint8Array>(data.asUint8Array()));
      },
    },
    { highWaterMark: 0 },
  );
}

/** What goes. Its end tells the other side that nothing more comes; `abort` closes the connection. */
export function writableOf(wire: Wire): WritableStream<Uint8Array> {
  return new WritableStream<Uint8Array>({
    write: async (part) => {
      await wire.write(part);
    },
    close: () => wire.shutdown("write"),
    abort: async () => {
      await wire.close();
    },
  });
}
