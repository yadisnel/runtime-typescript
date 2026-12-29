// How much a `multipart/form-data` that the server receives has (033 FR-016, `limits.multipart_*`).
import { HttpError } from "./http_error.ts";

const CONTENT_TOO_LARGE = 413;

export interface FormLimits {
  readonly parts: number;
  readonly files: number;
  /** The bytes of each part. */
  readonly part: number;
}

function tooLarge(what: string): HttpError {
  return new HttpError(CONTENT_TOO_LARGE, `The form has ${what}`);
}

/** Counts the parts of one form. */
export class FormCount {
  readonly #limits: FormLimits | undefined;
  #parts = 0;
  #files = 0;

  /** Without `limits` the form has what it wants, as the answer of a server that the program calls. */
  constructor(limits: FormLimits | undefined) {
    this.#limits = limits;
  }

  /** Counts a part with `length` bytes. */
  add(isFile: boolean, length: number): void {
    const limits = this.#limits;
    if (limits === undefined) {
      return;
    }
    this.#parts += 1;
    this.#files += isFile ? 1 : 0;
    if (this.#parts > limits.parts) {
      throw tooLarge(`more than ${limits.parts} parts`);
    }
    if (this.#files > limits.files) {
      throw tooLarge(`more than ${limits.files} files`);
    }
    if (length > limits.part) {
      throw tooLarge(`a part of more than ${limits.part} bytes`);
    }
  }
}
