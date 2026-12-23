// The body of a request or of a response (021 FR-003): a text that is read once.
import type { Headers } from "./headers.ts";
import { URLSearchParams } from "./url.ts";

const CONTENT_TYPE = "content-type";
const PLAIN_TEXT = "text/plain;charset=UTF-8";
const FORM = "application/x-www-form-urlencoded;charset=UTF-8";
const BYTE_ORDER_MARK = "\ufeff";

export type BodyText = string | URLSearchParams;

export class Body {
  #text: string | null;
  #isUsed = false;

  constructor(text: string | null) {
    this.#text = text;
  }

  get isPresent(): boolean {
    return this.#text !== null;
  }

  get isUsed(): boolean {
    return this.#isUsed;
  }

  /** The text, which nobody reads again. No body is an empty one that may be read many times. */
  take(): string {
    const text = this.#text;
    if (text === null) {
      return "";
    }
    if (this.#isUsed) {
      throw new TypeError("The body was already read");
    }
    this.#isUsed = true;
    return text;
  }

  /** What `text()` gives: the mark of the order of the bytes is no part of the text. */
  read(): string {
    const text = this.take();
    return text.startsWith(BYTE_ORDER_MARK) ? text.slice(1) : text;
  }

  copy(): Body {
    if (this.#isUsed) {
      throw new TypeError("A body that was already read has no copy");
    }
    return new Body(this.#text);
  }
}

/** The body that `given` is, with the header that says of what kind when `headers` has none. */
export function bodyOf(given: BodyText | null | undefined, headers: Headers): Body {
  if (given === undefined || given === null) {
    return new Body(null);
  }
  const isForm = given instanceof URLSearchParams;
  if (!headers.has(CONTENT_TYPE)) {
    headers.set(CONTENT_TYPE, isForm ? FORM : PLAIN_TEXT);
  }
  return new Body(isForm ? given.toString() : given.toWellFormed());
}
