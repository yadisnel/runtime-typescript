// `Blob` and `File`: bytes in memory that nobody writes, so a slice sees those of its blob.
import { ArrayBuffer, position, type View } from "../lang/array_buffer.ts";
import { retyped } from "../lang/native.ts";
import { Uint8Array } from "../lang/typed_arrays.ts";
import { TextDecoder, TextEncoder } from "./encoding.ts";
import { ReadableStream } from "./readable.ts";
import { type ReadableByteStreamController } from "./readable_bytes.ts";

/** What a `Blob` can be made of. */
export type BlobPart = ArrayBuffer | View | Blob | string;

/** The type of a `Blob`, and what is done with the ends of its lines. */
export interface BlobPropertyBag {
  endings?: "native" | "transparent";
  type?: string;
}

/** The type of a `File` and its date, in milliseconds. */
export interface FilePropertyBag extends BlobPropertyBag {
  lastModified?: number;
}

/** The bytes of each chunk of a stream. */
const CHUNK = 65_536;
const LINE_ENDS = /\r\n?/g;
/** The characters that a type may have. */
const TYPE = /^[ -~]*$/;

function typeOf(given: string): string {
  return TYPE.test(given) ? given.toLowerCase() : "";
}

/** The bytes of `source`, which may change them later. */
export function viewed(source: ArrayBuffer | View): Uint8Array {
  if (source instanceof ArrayBuffer) {
    return new Uint8Array(source);
  }
  return new Uint8Array(source.buffer, source.byteOffset, source.byteLength);
}

/**
 * What `given` is where a text may go too: an object that is no buffer and no view is the text that it has, as the
 * standard says.
 */
export function textOrBytes(given: ArrayBuffer | View): string | Uint8Array {
  if (given instanceof ArrayBuffer || ArrayBuffer.isView(given)) {
    return viewed(given);
  }
  const object: unknown = given;
  return String(object);
}

/** A copy of `parts`, one after the other. */
export function joined(parts: readonly Uint8Array[]): Uint8Array {
  const size = parts.reduce((sum, part) => sum + part.length, 0);
  const all = new Uint8Array(size);
  let place = 0;
  for (const part of parts) {
    all.set(part, place);
    place += part.length;
  }
  return all;
}

/**
 * Some bytes that do not change, with their type.
 * @example
 * ```ts
 * const blob = new Blob(["hello, ", "world"], { type: "text/plain" });
 * console.log(blob.size); // 12
 * console.log(await blob.slice(0, 5).text()); // hello
 * ```
 */
export class Blob {
  #bytes: Uint8Array;
  #type: string;

  constructor(blobParts: BlobPart[] = [], options: BlobPropertyBag = {}) {
    this.#type = typeOf(options.type ?? "");
    const [only] = blobParts;
    if (blobParts.length === 1 && only instanceof Blob) {
      this.#bytes = only.#bytes;
      return;
    }
    const encoder = new TextEncoder();
    const isNative = options.endings === "native";
    this.#bytes = joined(blobParts.map((part) => {
      if (part instanceof Blob) {
        return part.#bytes;
      }
      const content = typeof part === "string" ? part : textOrBytes(part);
      if (typeof content === "string") {
        return encoder.encode(isNative ? content.replace(LINE_ENDS, "\n") : content);
      }
      return content;
    }));
  }

  /** The bytes of `blob`, which nobody changes. No program can name this member. */
  static bytesOf$(blob: Blob): Uint8Array {
    return blob.#bytes;
  }

  get size(): number {
    return this.#bytes.length;
  }

  get type(): string {
    return this.#type;
  }

  slice(start: number = 0, end?: number, contentType: string = ""): Blob {
    const { length } = this.#bytes;
    const first = position(start, length);
    const last = end === undefined ? length : position(end, length);
    const made = new Blob([], { type: contentType });
    made.#bytes = this.#bytes.subarray(first, Math.max(first, last));
    return made;
  }

  async arrayBuffer(): Promise<ArrayBuffer> {
    return this.#bytes.slice().buffer;
  }

  async bytes(): Promise<Uint8Array> {
    return this.#bytes.slice();
  }

  async text(): Promise<string> {
    return new TextDecoder().decode(this.#bytes);
  }

  stream(): ReadableStream<Uint8Array> {
    return streamOfBytes(this.#bytes);
  }

  get [Symbol.toStringTag](): string {
    return "Blob";
  }

  /** The bytes, which nobody may write. */
  bytes$(): Uint8Array {
    return this.#bytes;
  }
}

/** A stream with a copy of `bytes`, a chunk at a time. */
export function streamOfBytes(bytes: Uint8Array): ReadableStream<Uint8Array> {
  let place = 0;
  return new ReadableStream<Uint8Array>({
    type: "bytes",
    pull: (given) => {
      const controller: ReadableByteStreamController = retyped(given);
      if (place < bytes.length) {
        controller.enqueue(bytes.slice(place, place + CHUNK));
        place += CHUNK;
      }
      if (place >= bytes.length) {
        controller.close();
        controller.byobRequest?.respond(0);
      }
    },
  });
}

/**
 * A `Blob` with a name and a date, as a form sends it.
 * @example
 * ```ts
 * const file = new File(["a,b\n"], "data.csv", { type: "text/csv" });
 * console.log(file.name); // data.csv
 * ```
 */
export class File extends Blob {
  readonly name: string;
  readonly lastModified: number;

  constructor(fileBits: BlobPart[], fileName: string, options: FilePropertyBag = {}) {
    super(fileBits, options);
    this.name = fileName.toWellFormed();
    this.lastModified = Math.trunc(options.lastModified ?? Date.now());
  }

  override get [Symbol.toStringTag](): string {
    return "File";
  }
}
