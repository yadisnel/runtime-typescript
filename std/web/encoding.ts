// `TextEncoder`, `TextDecoder` and their streams. The runtime decodes, and what a decoder keeps from one
// chunk to the next is in a few bytes that it reads and writes.
import { ArrayBuffer, checkView, type View } from "../lang/array_buffer.ts";
import { bytesNew, bytesResize, type Handle, stringLength } from "../lang/native.ts";
import { Uint8Array } from "../lang/typed_arrays.ts";
import {
  encodingDecode,
  encodingName,
  encodingNumber,
  encodingPut,
  encodingSize,
  encodingUnits,
} from "./native.ts";
import type { ReadableStream } from "./readable.ts";
import { TransformStream } from "./transform.ts";
import type { WritableStream } from "./writable.ts";

const UTF_8 = "utf-8";
/** The bytes that a decoder keeps. */
const STATE_BYTES = 8;
/** What `encodingDecode` is asked for, added up. */
const FATAL = 1;
const KEEPS_MARK = 2;
const IS_PARTIAL = 4;
const HIGH = /[\ud800-\udbff]$/;

/** What a `TextDecoder` does with the bytes that are no text, and with the byte order mark. */
export interface TextDecoderOptions {
  fatal?: boolean;
  ignoreBOM?: boolean;
}

/** Whether more bytes of the same text come after these. */
export interface TextDecodeOptions {
  stream?: boolean;
}

/** How many UTF-16 units `encodeInto` read, and how many bytes it wrote. */
export interface TextEncoderEncodeIntoResult {
  read: number;
  written: number;
}

/** Bytes that are all in use. */
function newBytes(length: number): Handle {
  const bytes = bytesNew(length);
  bytesResize(bytes, length);
  return bytes;
}

/**
 * Turns texts into bytes in UTF-8.
 * @example
 * ```ts
 * console.log(new TextEncoder().encode("é").length); // 2
 * ```
 */
export class TextEncoder {
  get encoding(): string {
    return UTF_8;
  }

  encode(input: string = ""): Uint8Array {
    const size = encodingSize(input);
    const bytes = newBytes(size);
    encodingPut(bytes, 0, size, input);
    return new Uint8Array(ArrayBuffer.withBytes$(bytes));
  }

  encodeInto(source: string, destination: Uint8Array): TextEncoderEncodeIntoResult {
    const start = destination.byteOffset;
    const bytes = ArrayBuffer.bytesOf$(destination.buffer);
    const written = encodingPut(bytes, start, start + destination.byteLength, source);
    const isWhole = written === encodingSize(source);
    return { read: isWhole ? stringLength(source) : encodingUnits(source, written), written };
  }

  get [Symbol.toStringTag](): string {
    return "TextEncoder";
  }
}

/**
 * Turns bytes into a text.
 * @example
 * ```ts
 * console.log(new TextDecoder().decode(new Uint8Array([104, 105]))); // hi
 * ```
 */
export class TextDecoder {
  readonly encoding: string;
  readonly fatal: boolean;
  readonly ignoreBOM: boolean;
  readonly #number: number;
  readonly #state: Handle = newBytes(STATE_BYTES);

  constructor(label: string = UTF_8, options?: TextDecoderOptions) {
    this.#number = encodingNumber(label);
    if (this.#number < 0) {
      const error = new RangeError(`The "${label}" encoding is not supported`);
      error.code = "ERR_ENCODING_NOT_SUPPORTED";
      throw error;
    }
    this.encoding = encodingName(this.#number);
    this.fatal = options?.fatal ?? false;
    this.ignoreBOM = options?.ignoreBOM ?? false;
  }

  get [Symbol.toStringTag](): string {
    return "TextDecoder";
  }

  decode(input?: ArrayBuffer | View, options?: TextDecodeOptions): string {
    const asked =
      (this.fatal ? FATAL : 0) +
      (this.ignoreBOM ? KEEPS_MARK : 0) +
      (options?.stream === true ? IS_PARTIAL : 0);
    if (input === undefined) {
      return encodingDecode(this.#number, this.#state, this.#state, 0, 0, asked);
    }
    if (input instanceof ArrayBuffer) {
      const whole = ArrayBuffer.bytesOf$(input);
      return encodingDecode(this.#number, this.#state, whole, 0, input.byteLength, asked);
    }
    checkView(input);
    const start = input.byteLength === 0 ? 0 : input.byteOffset;
    const bytes = ArrayBuffer.bytesOf$(input.buffer);
    return encodingDecode(this.#number, this.#state, bytes, start, start + input.byteLength, asked);
  }
}

/**
 * Turns a stream of texts into one of bytes in UTF-8.
 * @example
 * ```ts
 * const bytes = ReadableStream.from(["hi"]).pipeThrough(new TextEncoderStream());
 * console.log(await new Response(bytes).text()); // hi
 * ```
 */
export class TextEncoderStream {
  readonly readable: ReadableStream<Uint8Array>;
  readonly writable: WritableStream<string>;

  constructor() {
    const encoder = new TextEncoder();
    // Half of a character that the next chunk may complete.
    let half = "";
    const stream = new TransformStream<string, Uint8Array>({
      transform: (chunk, controller) => {
        const text = half + chunk;
        const isHalf = HIGH.test(text);
        half = isHalf ? text.slice(-1) : "";
        const whole = isHalf ? text.slice(0, -1) : text;
        if (whole !== "") {
          controller.enqueue(encoder.encode(whole));
        }
      },
      flush: (controller) => {
        if (half !== "") {
          controller.enqueue(encoder.encode(half));
        }
      },
    });
    this.readable = stream.readable;
    this.writable = stream.writable;
  }

  get [Symbol.toStringTag](): string {
    return "TextEncoderStream";
  }

  get encoding(): string {
    return UTF_8;
  }
}

/**
 * Turns a stream of bytes into one of texts, also when a character is cut between two parts.
 * @example
 * ```ts
 * const texts = new Blob(["hello"]).stream().pipeThrough(new TextDecoderStream());
 * for await (const text of texts) {
 *   console.log(text);
 * }
 * ```
 */
export class TextDecoderStream {
  readonly encoding: string;
  readonly fatal: boolean;
  readonly ignoreBOM: boolean;
  readonly readable: ReadableStream<string>;
  readonly writable: WritableStream<ArrayBuffer | View>;

  constructor(label: string = UTF_8, options?: TextDecoderOptions) {
    const decoder = new TextDecoder(label, options);
    this.encoding = decoder.encoding;
    this.fatal = decoder.fatal;
    this.ignoreBOM = decoder.ignoreBOM;
    const stream = new TransformStream<ArrayBuffer | View, string>({
      transform: (chunk, controller) => {
        const text = decoder.decode(chunk, { stream: true });
        if (text !== "") {
          controller.enqueue(text);
        }
      },
      flush: (controller) => {
        const text = decoder.decode();
        if (text !== "") {
          controller.enqueue(text);
        }
      },
    });
    this.readable = stream.readable;
    this.writable = stream.writable;
  }

  get [Symbol.toStringTag](): string {
    return "TextDecoderStream";
  }
}
