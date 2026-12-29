// The body of a request or of a response (021 FR-003): what the program gave, which is read once, or a stream of it.
import { ArrayBuffer, type View } from "../lang/array_buffer.ts";
import { Uint8Array } from "../lang/typed_arrays.ts";
import { Blob, streamOfBytes, viewed } from "./blob.ts";
import { TextDecoder, TextEncoder } from "./encoding.ts";
import { FormReader } from "./form_reader.ts";
import { FormData, formOf, multipartOf } from "./formdata.ts";
import type { Headers } from "./headers.ts";
import { ReadableStream, ReadableStreamDefaultReader } from "./readable.ts";
import { TransformStream } from "./transform.ts";
import { URLSearchParams } from "./url.ts";

const CONTENT_TYPE = "content-type";
const MULTIPART = "multipart/form-data";
const PLAIN_TEXT = "text/plain;charset=UTF-8";
const FORM = "application/x-www-form-urlencoded;charset=UTF-8";
const BYTE_ORDER_MARK = "\ufeff";

export type BodySource =
  | string
  | ArrayBuffer
  | Blob
  | FormData
  | ReadableStream<Uint8Array>
  | URLSearchParams
  | View;

/** A body that is all in memory. Nobody writes its bytes. */
type Content = string | Uint8Array;

function used(): TypeError {
  const error = new TypeError("The body was already read");
  error.code = "ERR_BODY_USED";
  return error;
}

export class Body {
  readonly #content: Content | null;
  #stream: ReadableStream<Uint8Array> | undefined;
  /** Whether the content was read with no stream. */
  #isTaken = false;

  constructor(content: Content | null, stream?: ReadableStream<Uint8Array>) {
    this.#content = content;
    this.#stream = stream;
  }

  get isPresent(): boolean {
    return this.#content !== null || this.#stream !== undefined;
  }

  get isUsed(): boolean {
    return this.#isTaken || this.#stream?.isDisturbed$ === true;
  }

  /** The body as a stream, always the same one; none for no body. */
  get stream(): ReadableStream<Uint8Array> | null {
    if (this.#stream === undefined && this.#content !== null) {
      this.#stream = streamOfBytes(this.#isTaken ? new Uint8Array() : bytesOf(this.#content));
      if (this.#isTaken) {
        this.#stream.disturb$();
      }
    }
    return this.#stream ?? null;
  }

  /** The whole content, which nobody reads again. No body is an empty one that may be read many times. */
  async take(): Promise<Content> {
    this.#check();
    if (this.#stream !== undefined) {
      return wholeOf(this.#stream);
    }
    if (this.#content === null) {
      return "";
    }
    this.#isTaken = true;
    return this.#content;
  }

  /** What `text()` gives: the mark of the order of the bytes is no part of the text. */
  async text(): Promise<string> {
    const content = await this.take();
    if (typeof content !== "string") {
      return new TextDecoder().decode(content);
    }
    return content.startsWith(BYTE_ORDER_MARK) ? content.slice(1) : content;
  }

  /** The bytes, for the program alone. */
  async bytes(): Promise<Uint8Array> {
    const content = await this.take();
    return typeof content === "string" ? new TextEncoder().encode(content) : content.slice();
  }

  async blob(type: string): Promise<Blob> {
    return new Blob([await this.take()], { type });
  }

  async form(type: string): Promise<FormData> {
    const stream = this.#stream;
    if (stream === undefined || !type.toLowerCase().startsWith(MULTIPART)) {
      return formOf(bytesOf(await this.take()), type);
    }
    this.#check();
    const form = new FormReader(type);
    await readChunks(stream, (chunk) => form.push(chunk));
    return form.end();
  }

  /** A second body with the same content. */
  copy(): Body {
    this.#check();
    if (this.#stream === undefined) {
      return new Body(this.#content);
    }
    const [own, other] = this.#stream.tee();
    this.#stream = own;
    return new Body(null, other);
  }

  /** The body for another request: this one is read. */
  move(): Body {
    this.#check();
    if (this.#stream !== undefined) {
      return new Body(
        null,
        this.#stream.pipeThrough(new TransformStream<Uint8Array, Uint8Array>()),
      );
    }
    this.#isTaken = this.#content !== null;
    return new Body(this.#content);
  }

  /** Whether the content is only in a stream, which is read once. */
  get isStream(): boolean {
    return this.#content === null && this.#stream !== undefined;
  }

  /** The same content, read or not, for a request that is sent again. It is no stream. */
  again(): Body {
    return new Body(this.#content);
  }

  #check(): void {
    if (this.isUsed || this.#stream?.locked === true) {
      throw used();
    }
  }
}

function bytesOf(content: Content): Uint8Array {
  return typeof content === "string" ? new TextEncoder().encode(content) : content;
}

/** Gives `take` each chunk of `stream`, up to its end. What `take` throws cancels the stream. */
async function readChunks(
  stream: ReadableStream<Uint8Array>,
  take: (chunk: Uint8Array) => void,
): Promise<void> {
  const reader = new ReadableStreamDefaultReader(stream);
  let result = await reader.read();
  while (!result.done) {
    const chunk: unknown = result.value;
    if (!(chunk instanceof Uint8Array)) {
      const error = new TypeError("A chunk of the body is not a Uint8Array");
      error.code = "ERR_INVALID_ARG_TYPE";
      await reader.cancel(error);
      throw error;
    }
    try {
      take(result.value);
    } catch (error) {
      await reader.cancel(error instanceof Error ? error : undefined);
      throw error;
    }
    result = await reader.read();
  }
}

/** Reads `stream` up to its end. */
async function wholeOf(stream: ReadableStream<Uint8Array>): Promise<Uint8Array> {
  const chunks: Uint8Array[] = [];
  await readChunks(stream, (chunk) => {
    chunks.push(chunk);
  });
  return new Blob(chunks).bytes$();
}

/** The body that `given` is, with the header that says of what type when `headers` has none. */
export function bodyOf(given: BodySource | null | undefined, headers: Headers): Body {
  if (given === undefined || given === null) {
    return new Body(null);
  }
  const typed = (type: string): void => {
    if (type !== "" && !headers.has(CONTENT_TYPE)) {
      headers.set(CONTENT_TYPE, type);
    }
  };
  if (typeof given === "string") {
    typed(PLAIN_TEXT);
    return new Body(given.toWellFormed());
  }
  if (given instanceof URLSearchParams) {
    typed(FORM);
    return new Body(given.toString());
  }
  if (given instanceof ReadableStream) {
    if (given.isDisturbed$ || given.locked) {
      throw used();
    }
    return new Body(null, given);
  }
  if (given instanceof FormData || given instanceof Blob) {
    const blob = given instanceof FormData ? multipartOf(given) : given;
    typed(blob.type);
    return new Body(blob.bytes$());
  }
  return new Body(viewed(given).slice());
}

/** What `Request` and `Response` share: the ways to read a body. */
export abstract class Message {
  #body: Body = new Body(null);

  abstract readonly headers: Headers;

  get body(): ReadableStream<Uint8Array> | null {
    return this.#body.stream;
  }

  get bodyUsed(): boolean {
    return this.#body.isUsed;
  }

  async arrayBuffer(): Promise<ArrayBuffer> {
    return (await this.#body.bytes()).buffer;
  }

  bytes(): Promise<Uint8Array> {
    return this.#body.bytes();
  }

  blob(): Promise<Blob> {
    return this.#body.blob(this.#type());
  }

  formData(): Promise<FormData> {
    return this.#body.form(this.#type());
  }

  async json(): Promise<unknown> {
    return JSON.parse(await this.#body.text());
  }

  text(): Promise<string> {
    return this.#body.text();
  }

  // What follows is for the classes of the library.

  get body$(): Body {
    return this.#body;
  }

  set body$(body: Body) {
    this.#body = body;
  }

  #type(): string {
    return this.headers.get(CONTENT_TYPE) ?? "";
  }
}
