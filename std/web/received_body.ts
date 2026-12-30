// The body of a request that the server has received. One that passes `limits.body` is not here: its client
// waits until `bodyLimit` says how much of it the program takes.
import { Call } from "../lang/calls.ts";
import { retyped } from "../lang/native.ts";
import type { Uint8Array } from "../lang/typed_arrays.ts";
import { streamOf } from "./arriving.ts";
import { Body } from "./body.ts";
import { bytesFrom, withBytes } from "./call_bytes.ts";
import type { ContentEncoding } from "./coding.ts";
import type { FormLimits } from "./form_limits.ts";
import { HttpError, type HttpErrorOptions } from "./http_error.ts";
import { requestModule, wholeOf } from "./native.ts";
import { ReadableStream } from "./readable.ts";
import type { Request as Asked } from "./request.ts";

/** The operations of `crates/rt-std-http`, by their number in its `request.rs`. */
const BODY: i64 = 15;
const ALLOW: i64 = 16;
const DECODE: i64 = 17;
const SIZES: i64 = 18;
const PART: i64 = 34;
/** The limit of a program that says none: `limits.body`. */
const USUAL: i64 = -1;
/** The kinds of a body, as the server gives them. */
const NO_BODY: i64 = 0;
const TEXT: i64 = 1;
const LARGE: i64 = 3;
const REFUSED: i64 = 4;
const BAD_REQUEST = 400;
const REQUEST_TIMEOUT = 408;
const CONTENT_TOO_LARGE = 413;
const UNSUPPORTED = 415;
const CODING = "content-encoding";
const LENGTH = "content-length";
const IDENTITY = "identity";
const GZIP = "gzip";
/** The other name of gzip (RFC 9110, section 8.4.1.3). */
const OLD_GZIP = "x-gzip";

function tooLarge(): HttpError {
  return new HttpError(CONTENT_TOO_LARGE, "The body is too large");
}

/** The error of a body that did not come, for the reason that the status `status` has. */
function missing(status: i64): HttpError {
  if (status === wholeOf(CONTENT_TOO_LARGE)) {
    return tooLarge();
  }
  return status === wholeOf(REQUEST_TIMEOUT)
    ? new HttpError(REQUEST_TIMEOUT, "The body took too long")
    : new HttpError(BAD_REQUEST, "The body did not arrive");
}

/** The body that an answer of the server has. */
function bodyOf(call: Call): Body {
  const kind = call.numberAt(0);
  if (kind === NO_BODY) {
    return new Body(null);
  }
  return new Body(kind === TEXT ? call.textAt(0) : bytesFrom(call, call.numberAt(1)));
}

/** A body whose reader gets the error of its size. */
function unread(): Body {
  const pull = (): void => {
    throw tooLarge();
  };
  return new Body(null, new ReadableStream<Uint8Array>({ pull }));
}

/** What `limits.multipart_*` of the project says. */
function readLimits(): FormLimits {
  const call = new Call(requestModule(), SIZES).number(0);
  call.now();
  const limits = {
    parts: Number(call.numberAt(1)),
    files: Number(call.numberAt(2)),
    part: Number(call.numberAt(3)),
  };
  call.end();
  return limits;
}

let formLimits: FormLimits | undefined;

/** Gives `body` the limits of the forms. */
function limited(body: Body): Body {
  formLimits ??= readLimits();
  body.formLimits = formLimits;
  return body;
}

/** The body of one request, and how much of it the program takes. */
export class ReceivedBody {
  readonly #id: number;
  #limit: i64 | undefined = undefined;
  #codings: readonly ContentEncoding[] = [];
  /** Whether it is on its way. */
  #isLarge = false;

  constructor(id: number) {
    this.#id = id;
  }

  #call(operation: i64): Call {
    return new Call(requestModule(), operation).number(wholeOf(this.#id));
  }

  /** Takes up to `bytes`. The last call counts, which is that of the folder nearest to the handler. */
  limit(bytes: i64): void {
    this.#limit = bytes;
  }

  /** Takes a body in one of `codings`. The last call counts here too. */
  decode(codings: readonly ContentEncoding[]): void {
    this.#codings = codings;
  }

  /** The body for the request. Nobody reads one that is on its way before `whole`. */
  open(): Body {
    const call = this.#call(BODY);
    call.now();
    this.#isLarge = call.numberAt(0) === LARGE;
    const body = this.#isLarge ? unread() : bodyOf(call);
    call.end();
    return limited(body);
  }

  /**
   * Gives `request` its body, without its coding, if it is not longer than what the program takes. One that is on its way
   * comes in parts, as the program reads it, and one in a coding comes first. Nothing when there is nothing to wait for.
   */
  whole(request: Request): Promise<void> | undefined {
    const limit = this.#limit;
    const asked = retyped<Request, Asked>(request);
    if (asked.bodyUsed || !asked.body$.isPresent) {
      return undefined;
    }
    const coding = this.#codingOf(asked);
    if (this.#isLarge) {
      if (limit === undefined) {
        throw tooLarge();
      }
      this.#isLarge = false;
      if (coding !== undefined) {
        return this.#arrived(asked, limit, coding);
      }
      if (Number(asked.headers.get(LENGTH) ?? 0) > Number(limit)) {
        throw tooLarge();
      }
      asked.body$ = limited(new Body(null, this.#arriving(limit)));
      return undefined;
    }
    if (limit !== undefined && wholeOf(asked.body$.size) > limit) {
      throw tooLarge();
    }
    limited(asked.body$);
    this.#decoded(asked, coding);
    return undefined;
  }

  /** The body in parts. Its reader gets the error of one that is longer than `limit`, or that does not come. */
  #arriving(limit: i64): ReadableStream<Uint8Array> {
    const part = async (): Promise<Uint8Array> => {
      const call = this.#call(PART).number(limit);
      await call.start();
      const [kind, value] = [call.numberAt(0), call.numberAt(1)];
      if (kind === REFUSED) {
        call.end();
        throw missing(value);
      }
      const bytes = bytesFrom(call, value);
      call.end();
      return bytes;
    };
    // The answer ends a body that nobody reads.
    return streamOf({ part, leave: () => {} }, undefined);
  }

  async #arrived(request: Asked, limit: i64, coding: ContentEncoding): Promise<void> {
    const call = this.#call(ALLOW).number(limit);
    await call.start();
    if (call.numberAt(0) === REFUSED) {
      const status = call.numberAt(1);
      call.end();
      throw missing(status);
    }
    request.body$ = limited(bodyOf(call));
    call.end();
    this.#decoded(request, coding);
  }

  /** The coding of the body of `request`, which is one of those that the program takes; nothing for a body as it is. */
  #codingOf({ headers }: Asked): ContentEncoding | undefined {
    const given = (headers.get(CODING) ?? "").split(",").map((name) => name.trim().toLowerCase());
    const names = given.filter((name) => name !== "" && name !== IDENTITY);
    const [first] = names;
    if (first === undefined) {
      return undefined;
    }
    const name = first === OLD_GZIP ? GZIP : first;
    const coding = this.#codings.find((own) => own === name);
    if (coding === undefined || names.length > 1) {
      const accepted = this.#codings.length === 0 ? IDENTITY : this.#codings.join(", ");
      // RFC 9110, section 15.5.16.
      const options: HttpErrorOptions = { headers: [["accept-encoding", accepted]] };
      throw new HttpError(UNSUPPORTED, `The coding of the body is not ${accepted}`, options);
    }
    return coding;
  }

  /** Takes the coding of the body of `request` away. The limit is that of the bytes without it. */
  #decoded(request: Asked, coding: ContentEncoding | undefined): void {
    const { contentBytes } = request.body$;
    if (coding === undefined || contentBytes === null) {
      return;
    }
    const call = withBytes(
      this.#call(DECODE).number(this.#limit ?? USUAL).text(coding),
      contentBytes,
    );
    call.now();
    if (call.numberAt(0) === REFUSED) {
      const status = call.numberAt(1);
      call.end();
      throw status === wholeOf(CONTENT_TOO_LARGE)
        ? tooLarge()
        : new HttpError(BAD_REQUEST, `The body is not in the coding ${coding}`);
    }
    request.body$ = limited(bodyOf(call));
    call.end();
    request.headers.delete(CODING);
    request.headers.delete(LENGTH);
  }
}
