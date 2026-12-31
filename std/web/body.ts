// The body of a request or of a response: what the program gave, which is read once, or a stream of it.
import { ArrayBuffer, type View } from "../lang/array_buffer.ts";
import { Uint8Array } from "../lang/typed_arrays.ts";
import { Blob, streamOfBytes, textOrBytes } from "./blob.ts";
import { TextDecoder, TextEncoder } from "./encoding.ts";
import type { FormLimits } from "./form_limits.ts";
import { FormReader } from "./form_reader.ts";
import { FormData, formOf, multipartOf } from "./formdata.ts";
import type { Headers } from "./headers.ts";
import { ReadableStream, ReadableStreamDefaultReader } from "./readable.ts";
import { silence } from "./stream_parts.ts";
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

/** A body that the server has and sends by itself, unless the program reads it. */
export interface KeptBody {
  /** Where the request has it. */
  readonly place: number;
  readonly length: number;
  /** Whether the server has it in the codings that the clients take, so nobody else encodes it. */
  readonly isCoded?: boolean;
  open(): ReadableStream<Uint8Array>;
}

/** A body that is all in memory. Nobody writes its bytes. */
type Content = string | Uint8Array;

export function used(): TypeError {
  const error = new TypeError("The body was already read");
  error.code = "ERR_BODY_USED";
  return error;
}

/** @internal */
export class Body {
  readonly #content: Content | null;
  #stream: ReadableStream<Uint8Array> | undefined;
  /** Whether the content was read with no stream. */
  #isTaken = false;
  readonly #kept: KeptBody | undefined;
  /** The form that `formAhead` read and that the program has yet to read. */
  #form: FormData | undefined;
  /** How much a form in the body has, for the body of a request that the server receives. */
  formLimits: FormLimits | undefined;

  constructor(content: Content | null, stream?: ReadableStream<Uint8Array>, kept?: KeptBody) {
    this.#content = content;
    this.#stream = stream;
    this.#kept = kept;
  }

  get isPresent(): boolean {
    return this.#content !== null || this.isStream;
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
    return this.#opened() ?? null;
  }

  /** The stream of a body that has one. */
  #opened(): ReadableStream<Uint8Array> | undefined {
    if (this.#kept !== undefined) {
      this.#stream ??= this.#kept.open();
    }
    return this.#stream;
  }

  /** Where the server has the body, when nobody has read any of it. */
  get place(): number | undefined {
    return this.isUsed || this.#stream?.locked === true ? undefined : this.#kept?.place;
  }

  /** Whether the server sends it in the coding of each client. */
  get isCoded(): boolean {
    return this.place !== undefined && this.#kept?.isCoded === true;
  }

  /** How many bytes there are, for a body that the server has. */
  get length(): number | undefined {
    return this.#kept?.length;
  }

  /** How many bytes there are, or 0 for a stream, which does not say it. */
  get size(): number {
    const content = this.#content;
    return this.#kept?.length ?? (content === null ? 0 : bytesOf(content).length);
  }

  /**
   * The content that is in memory, for who does not take it from the program, which may answer again with the same body;
   * `null` for a stream and for no body.
   */
  get content(): Content | null {
    this.#check();
    return this.#content;
  }

  /** The bytes of `content`, which nobody may write. */
  get contentBytes(): Uint8Array | null {
    const { content } = this;
    return content === null ? null : bytesOf(content);
  }

  /** What reads all of a body that is a stream. */
  reader(): ReadableStreamDefaultReader<Uint8Array> {
    this.#check();
    return new ReadableStreamDefaultReader(this.stream ?? streamOfBytes(new Uint8Array()));
  }

  /** The whole content, which nobody reads again. No body is an empty one that may be read many times. */
  async take(): Promise<Content> {
    this.#check();
    const stream = this.#opened();
    if (stream !== undefined) {
      return wholeOf(stream);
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

  /** The form for the library: the program can still read it, once, with its files. */
  async formAhead(type: string): Promise<FormData> {
    this.#form = await this.form(type);
    return this.#form;
  }

  async form(type: string): Promise<FormData> {
    const ahead = this.#form;
    if (ahead !== undefined) {
      this.#form = undefined;
      return ahead;
    }
    const stream = this.#opened();
    if (stream === undefined || !type.toLowerCase().startsWith(MULTIPART)) {
      return formOf(bytesOf(await this.take()), type, this.formLimits);
    }
    this.#check();
    const form = new FormReader(type, this.formLimits);
    await readChunks(stream, (chunk) => form.push(chunk));
    return form.end();
  }

  /** A second body with the same content. */
  copy(): Body {
    this.#check();
    const copy = this.#stream === undefined
      ? new Body(this.#content, undefined, this.#kept)
      : new Body(null, this.#fork(this.#stream));
    copy.formLimits = this.formLimits;
    return copy;
  }

  /** Reads `stream` twice: this body has one of the two, and the other is given. */
  #fork(stream: ReadableStream<Uint8Array>): ReadableStream<Uint8Array> {
    const [own, other] = stream.tee();
    this.#stream = own;
    return other;
  }

  /** The body for another request: this one is read. */
  move(): Body {
    this.#check();
    const stream = this.#opened();
    if (stream !== undefined) {
      return new Body(null, stream.pipeThrough(new TransformStream<Uint8Array, Uint8Array>()));
    }
    this.#isTaken = this.#content !== null;
    return new Body(this.#content);
  }

  /** Whether the content is only in a stream, which is read once. */
  get isStream(): boolean {
    return this.#content === null && (this.#stream !== undefined || this.#kept !== undefined);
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

/** A chunk of a body: that it is one, only the type of its stream says. */
export function chunkOf(value: unknown): Uint8Array {
  if (value instanceof Uint8Array) {
    return value;
  }
  const error = new TypeError("A chunk of the body is not a Uint8Array");
  error.code = "ERR_INVALID_ARG_TYPE";
  throw error;
}

/** Gives `take` each chunk of `stream`, up to its end. What `take` throws cancels the stream. */
async function readChunks(
  stream: ReadableStream<Uint8Array>,
  take: (chunk: Uint8Array) => void,
): Promise<void> {
  const reader = new ReadableStreamDefaultReader(stream);
  let result = await reader.read();
  while (!result.done) {
    try {
      take(chunkOf(result.value));
    } catch (error) {
      // One of the two streams of a `tee` is cancelled when the other one is too, which may never come.
      silence(reader.cancel(error instanceof Error ? error : undefined));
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
  const content = textOrBytes(given);
  if (typeof content === "string") {
    typed(PLAIN_TEXT);
    return new Body(content);
  }
  return new Body(content.slice());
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

  /** The form, which the program can still read once. */
  formAhead$(): Promise<FormData> {
    return this.#body.formAhead(this.#type());
  }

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
