// `CompressionStream` and `DecompressionStream` over the formats that the runtime has.
import { ArrayBuffer, checkView, type View } from "../lang/array_buffer.ts";
import { Uint8Array } from "../lang/typed_arrays.ts";
import { FinalizationRegistry } from "../lang/weak.ts";
import { viewed } from "./blob.ts";
import {
  compressionClose,
  compressionFeed,
  compressionFinish,
  compressionOpen,
  compressionTake,
} from "./native.ts";
import type { ReadableStream } from "./readable.ts";
import { TransformStream, type TransformStreamDefaultController } from "./transform.ts";
import type { WritableStream } from "./writable.ts";

/** The formats, by their number in the runtime. */
const FORMATS = ["brotli", "deflate", "deflate-raw", "gzip"];

/** The bytes after which the runtime stops, and may have more. */
const STEP = 1024 * 1024;

type Output = TransformStreamDefaultController<Uint8Array>;

/** Closes in the runtime the streams that the program left before their end. */
const left = new FinalizationRegistry<number>((id) => compressionClose(id));

function malformed(): TypeError {
  const error = new TypeError("The compressed data was not valid");
  error.code = "ERR_ENCODING_INVALID_DATA";
  return error;
}

/** One stream of the runtime. */
class Codec {
  readonly #id: number;

  constructor(format: string, isDecoder: boolean) {
    const number = FORMATS.indexOf(format);
    if (number < 0) {
      const error = new TypeError(`The compression format '${format}' is not supported`);
      error.code = "ERR_INVALID_ARG_VALUE";
      throw error;
    }
    this.#id = compressionOpen(number, isDecoder);
    left.register(this, this.#id);
  }

  /** Puts in `output` the first part of what `chunk` gives. Gives its size. */
  feed(chunk: ArrayBuffer | View, output: Output): number {
    if (!(chunk instanceof ArrayBuffer)) {
      checkView(chunk);
    }
    const bytes = viewed(chunk);
    if (bytes.length === 0) {
      return 0;
    }
    const start = bytes.byteOffset;
    const handle = ArrayBuffer.bytesOf$(bytes.buffer);
    return this.#give(compressionFeed(this.#id, handle, start, start + bytes.length), output);
  }

  /**
   * The same with all of what `chunk` gives. Each part waits until the reader took the last one: a few bytes may give
   * millions.
   */
  async expand(chunk: ArrayBuffer | View, output: Output): Promise<void> {
    let size = this.feed(chunk, output);
    const none = ArrayBuffer.bytesOf$(new ArrayBuffer(0));
    while (size >= STEP) {
      await output.drained$();
      size = this.#give(compressionFeed(this.#id, none, 0, 0), output);
    }
  }

  finish(output: Output): void {
    this.#give(compressionFinish(this.#id), output);
    this.close();
  }

  close(): void {
    compressionClose(this.#id);
  }

  /** Puts in `output` the bytes that the runtime has: `told` is their number, below zero for a malformed input. */
  #give(told: number, output: Output): number {
    const size = told < 0 ? -told - 1 : told;
    if (size > 0) {
      const bytes = new Uint8Array(size);
      compressionTake(this.#id, ArrayBuffer.bytesOf$(bytes.buffer));
      output.enqueue(bytes);
    }
    if (told < 0) {
      this.close();
      throw malformed();
    }
    return size;
  }
}

function transformOf(
  codec: Codec,
  transform: (chunk: ArrayBuffer | View, output: Output) => void | Promise<void>,
): TransformStream<ArrayBuffer | View, Uint8Array> {
  return new TransformStream<ArrayBuffer | View, Uint8Array>({
    transform,
    flush: (output) => codec.finish(output),
    cancel: () => codec.close(),
  });
}

/**
 * Compresses a stream of bytes.
 * @example
 * ```ts
 * const packed = new Blob(["hello"]).stream().pipeThrough(new CompressionStream("gzip"));
 * const back = packed.pipeThrough(new DecompressionStream("gzip"));
 * console.log(await new Response(back).text()); // hello
 * ```
 */
export class CompressionStream {
  readonly readable: ReadableStream<Uint8Array>;
  readonly writable: WritableStream<ArrayBuffer | View>;

  constructor(format: string) {
    const codec = new Codec(format, false);
    const { readable, writable } = transformOf(codec, (chunk, output) => {
      codec.feed(chunk, output);
    });
    this.readable = readable;
    this.writable = writable;
  }

  get [Symbol.toStringTag](): string {
    return "CompressionStream";
  }
}

/**
 * Decompresses a stream of bytes.
 * @example
 * ```ts
 * async function unpacked(file: Blob): Promise<string> {
 *   return await new Response(file.stream().pipeThrough(new DecompressionStream("gzip"))).text();
 * }
 * ```
 */
export class DecompressionStream {
  readonly readable: ReadableStream<Uint8Array>;
  readonly writable: WritableStream<ArrayBuffer | View>;

  constructor(format: string) {
    const codec = new Codec(format, true);
    const { readable, writable } = transformOf(codec, (chunk, output) =>
      codec.expand(chunk, output));
    this.readable = readable;
    this.writable = writable;
  }

  get [Symbol.toStringTag](): string {
    return "DecompressionStream";
  }
}
