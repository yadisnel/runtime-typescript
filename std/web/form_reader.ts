// The parts of a `multipart/form-data` as its bytes arrive (021 FR-008): only the part that is being read is in pieces.
import { ArrayBuffer } from "../lang/array_buffer.ts";
import { Uint8Array } from "../lang/typed_arrays.ts";
import { joined } from "./blob.ts";
import { FormCount, type FormLimits } from "./form_limits.ts";
import { appendPart, FormData, formOf, malformed, PART_TEXTS } from "./formdata.ts";
import { formParts } from "./native.ts";

const TAB = 9;
const LINE_FEED = 10;
const RETURN = 13;
const SPACE = 32;
const DASH = 45;
const NEW_LINE = new Uint8Array([RETURN, LINE_FEED]);
const HEAD_END = new Uint8Array([RETURN, LINE_FEED, RETURN, LINE_FEED]);
const DASHES = new Uint8Array([DASH, DASH]);
/** The most bytes that a boundary, or the headers of a part, take: what `formParts` reads. */
const MAX_HEAD = 8 << 10;

/** What the next bytes are: the first boundary, what is after a boundary, a value, or what is after the last part. */
type Place = "opening" | "head" | "value" | "end";

function startsWith(bytes: Uint8Array, wanted: Uint8Array, at: number): boolean {
  return at + wanted.length <= bytes.length &&
    wanted.every((byte, place) => bytes.at(at + place) === byte);
}

function isBlank(byte: number | undefined): boolean {
  return byte === SPACE || byte === TAB;
}

/** Where `wanted`, which starts with a carriage return, is in `bytes`, or -1. */
function find(bytes: Uint8Array, wanted: Uint8Array): number {
  let at = bytes.indexOf(RETURN);
  while (at !== -1 && !startsWith(bytes, wanted, at)) {
    at = bytes.indexOf(RETURN, at + 1);
  }
  return at;
}

export class FormReader {
  readonly #type: string;
  readonly #form: FormData = new FormData();
  readonly #count: FormCount;
  #place: Place = "opening";
  /** The bytes that nobody read yet. */
  #rest: Uint8Array = new Uint8Array();
  /** The first boundary, with its two dashes. */
  #opening: Uint8Array = new Uint8Array();
  /** A boundary that is not the first one: with the end of line before it. */
  #boundary: Uint8Array = new Uint8Array();
  /** What `formParts` says of the part being read, and the pieces of its value. */
  #texts: string[] = [];
  #pieces: Uint8Array[] = [];

  /** `type` is the type of the body, with its boundary. */
  constructor(type: string, limits?: FormLimits) {
    this.#type = type;
    this.#count = new FormCount(limits);
  }

  push(chunk: Uint8Array): void {
    this.#rest = joined([this.#rest, chunk]);
    while (this.#step()) {
      // Each step reads a boundary, some headers or a value.
    }
  }

  /** The form, when the body has no more bytes. */
  end(): FormData {
    if (this.#place === "end") {
      if (this.#rest.length !== 0 && !this.#isNewLine()) {
        throw malformed();
      }
      return this.#form;
    }
    if (this.#texts.length !== 0) {
      throw malformed();
    }
    // A form with no part, or no form.
    return formOf(joined([this.#opening, this.#rest]), this.#type);
  }

  /** Reads one thing; false when its bytes did not arrive. */
  #step(): boolean {
    switch (this.#place) {
      case "opening":
        return this.#readOpening();
      case "head":
        return this.#readHead();
      case "value":
        return this.#readValue();
      case "end":
        if (this.#rest.length > NEW_LINE.length) {
          throw malformed();
        }
        return false;
    }
  }

  #isNewLine(): boolean {
    return this.#rest.length === NEW_LINE.length && startsWith(this.#rest, NEW_LINE, 0);
  }

  #readOpening(): boolean {
    let end = find(this.#rest, NEW_LINE);
    if (end === -1) {
      this.#checkHead();
      return false;
    }
    while (end > 0 && isBlank(this.#rest.at(end - 1))) {
      end -= 1;
    }
    this.#opening = this.#rest.slice(0, end);
    this.#boundary = joined([NEW_LINE, this.#opening]);
    this.#rest = this.#rest.subarray(end);
    this.#place = "head";
    return true;
  }

  #readHead(): boolean {
    if (startsWith(this.#rest, DASHES, 0)) {
      this.#rest = this.#rest.subarray(DASHES.length);
      this.#place = "end";
      return true;
    }
    const end = find(this.#rest, HEAD_END);
    if (end === -1) {
      this.#checkHead();
      return false;
    }
    const start = end + HEAD_END.length;
    // A form with this part alone, which has no value.
    const alone = joined([this.#opening, this.#rest.subarray(0, start), this.#boundary, DASHES]);
    this.#texts = formParts(ArrayBuffer.bytesOf$(alone.buffer), 0, alone.length, this.#type);
    if (this.#texts.length !== PART_TEXTS) {
      throw malformed();
    }
    this.#rest = this.#rest.subarray(start);
    this.#place = "value";
    return true;
  }

  #readValue(): boolean {
    const end = find(this.#rest, this.#boundary);
    if (end === -1) {
      // The start of a boundary may be at the end.
      const known = Math.max(0, this.#rest.length - this.#boundary.length + 1);
      if (known > 0) {
        this.#pieces.push(this.#rest.subarray(0, known));
        this.#rest = this.#rest.subarray(known);
      }
      return false;
    }
    this.#pieces.push(this.#rest.subarray(0, end));
    appendPart(this.#form, this.#texts, 0, joined(this.#pieces), this.#count);
    this.#pieces = [];
    this.#rest = this.#rest.subarray(end + this.#boundary.length);
    this.#place = "head";
    return true;
  }

  #checkHead(): void {
    if (this.#rest.length > MAX_HEAD) {
      throw malformed();
    }
  }
}
