// `compress` of `rt:http`: the bodies of the answers in the coding that each client takes.
import { retyped } from "../lang/native.ts";
import { Uint8Array } from "../lang/typed_arrays.ts";
import { Body } from "./body.ts";
import { Coding, type ContentEncoding, END, FLUSH, WAIT } from "./coding.ts";
import type { Ctx } from "./context.ts";
import { type Middleware, middleware } from "./middleware.ts";
import { wholeOf } from "./native.ts";
import { ReadableStream, type ReadableStreamDefaultReader } from "./readable.ts";
import type { Response as Answer } from "./response.ts";

/** With fewer bytes than these, the headers weigh more than what the coding saves. */
const MIN_SIZE: i64 = 1024;
/** The most bytes that are encoded at once: a longer body goes in chunks, and the core does other work between them. */
const WHOLE_MAX = 65_536;
const LEVEL: i32 = 6;
const LAST_LEVEL: i32 = 9;
const PARTIAL = 206;
/** The headers of a request that speak of the bytes of a file as it is. */
const OF_THE_FILE = ["range", "if-match", "if-unmodified-since"];
/** The types that are text or that have not been compressed. */
const TYPES =
  /^(?:text\/|image\/(?:svg\+xml|x-icon|bmp)|font\/(?:otf|ttf)|application\/(?:json|javascript|xml|wasm|x-ndjson|[^;\s]+\+(?:json|xml)))/i;

/** Which answers are compressed, and how much. */
export interface CompressOptions {
  /** The codings that a client may get, the preferred one first: brotli, gzip and zstd by default. */
  encodings?: ContentEncoding[];
  /** A body with fewer bytes goes as it is: 1024 by default. */
  minSize?: i64;
  /** From 1, the fastest, to 9, the one that saves the most bytes. It is 6 by default, and zstd has only one. */
  level?: i32;
}

/** How much the client wants each coding that its `Accept-Encoding` names (RFC 9110, section 12.5.3). */
function weightsOf(accepted: string): Map<string, number> {
  const weights = new Map<string, number>();
  for (const item of accepted.toLowerCase().split(",")) {
    const [name = "", ...parameters] = item.split(";").map((part) => part.trim());
    const weight = parameters.find((parameter) => parameter.startsWith("q="));
    weights.set(name, weight === undefined ? 1 : Number(weight.slice(2)));
  }
  return weights;
}

/** The coding of `encodings` that the client wants most; nothing when it takes none, or wants the body as it is more. */
function chosen(accepted: string, encodings: readonly ContentEncoding[]):
  | ContentEncoding
  | undefined {
  const weights = weightsOf(accepted);
  const least = weights.get("identity") ?? 0;
  let best: ContentEncoding | undefined;
  let most = 0;
  for (const encoding of encodings) {
    const weight = weights.get(encoding) ?? weights.get("*") ?? 0;
    if (weight > most && weight >= least) {
      best = encoding;
      most = weight;
    }
  }
  return best;
}

/** Whether a coding may make the body of the answer shorter. */
function isCompressible({ status, headers }: Response, body: Body): boolean {
  return body.isPresent &&
    !body.isCoded &&
    status !== PARTIAL &&
    !headers.has("content-encoding") &&
    !(headers.get("cache-control") ?? "").includes("no-transform") &&
    TYPES.test(headers.get("content-type") ?? "");
}

/** The tag of the same content in another coding: its bytes are others, so it is a weak one. */
function weak(tag: string): string {
  return tag.startsWith("W/") ? tag : `W/${tag}`;
}

/** Whether the client has the answer already, by the tags that it sends. */
function isKnown(given: string | null, tag: string | null): boolean {
  if (given === null || tag === null) {
    return false;
  }
  return given.split(",").some((one) => one.trim() === "*" || weak(one.trim()) === weak(tag));
}

/** What `reader` gives, in a coding. The client gets each chunk at once when `isLive`. */
function encoded(
  reader: ReadableStreamDefaultReader<Uint8Array>,
  coding: Coding,
  isLive: boolean,
): ReadableStream<Uint8Array> {
  return new ReadableStream<Uint8Array>({
    pull: async (controller) => {
      let out = new Uint8Array();
      while (out.length === 0) {
        const result = await reader.read();
        if (result.done) {
          controller.enqueue(coding.give(new Uint8Array(), END));
          controller.close();
          return;
        }
        out = coding.give(result.value, isLive ? FLUSH : WAIT);
      }
      controller.enqueue(out);
    },
    cancel: async () => {
      coding.leave();
      await reader.cancel();
    },
  });
}

/** The body in the coding `encoding`, or nothing when it is better as it is. */
function encodedBody(body: Body, encoding: ContentEncoding, minSize: i64, level: i32):
  | Body
  | undefined {
  const { contentBytes: bytes, length } = body;
  if (bytes === null) {
    // One of the program may stop between two chunks, as one of events does, and a file does not.
    return length !== undefined && wholeOf(length) < minSize
      ? undefined
      : new Body(null, encoded(body.reader(), Coding.of(encoding, level), length === undefined));
  }
  if (wholeOf(bytes.length) < minSize) {
    return undefined;
  }
  if (bytes.length > WHOLE_MAX) {
    return new Body(null, encoded(new Body(bytes).reader(), Coding.of(encoding, level), false));
  }
  const out = Coding.of(encoding, level).give(bytes, END);
  return out.length < bytes.length ? new Body(out) : undefined;
}

/** An answer as `response` with other headers and another body. A program may use `response` again. */
function answerWith({ status, statusText }: Response, headers: Headers, body: Body): Response {
  const response = new Response(null, { status, statusText, headers });
  retyped<Response, Answer>(response).body$ = body;
  return response;
}

function compressed(
  ctx: Ctx,
  response: Response,
  { encodings = ["br", "gzip", "zstd"], minSize = MIN_SIZE, level = LEVEL }: CompressOptions,
): Response {
  const body = retyped<Response, Answer>(response).body$;
  if (!isCompressible(response, body)) {
    return response;
  }
  ctx.header("vary", "accept-encoding");
  const encoding = chosen(ctx.headers.get("accept-encoding") ?? "", encodings);
  if (encoding === undefined || OF_THE_FILE.some((name) => ctx.headers.has(name))) {
    return response;
  }
  const headers = new Headers(response.headers);
  const tag = headers.get("etag");
  if (tag !== null) {
    headers.set("etag", weak(tag));
  }
  if (body.place !== undefined && isKnown(ctx.headers.get("if-none-match"), tag)) {
    // The server sees that the client has the file, and answers with a 304.
    return answerWith(response, headers, body);
  }
  const other = encodedBody(body, encoding, minSize, level);
  if (other === undefined) {
    return response;
  }
  headers.set("content-encoding", encoding);
  headers.delete("content-length");
  return answerWith(response, headers, other);
}

/**
 * Compresses the answers of a folder that are of text, for the clients that take it.
 * @example
 * ```ts
 * export const texts = compress({ encodings: ["br", "gzip"], minSize: 512 });
 * ```
 */
export function compress(options: CompressOptions = {}): Middleware {
  const { level = LEVEL } = options;
  if (level < 1 || level > LAST_LEVEL) {
    throw new RangeError(`The level ${level} is not between 1 and ${LAST_LEVEL}`);
  }
  return middleware(async (ctx, next) => compressed(ctx, await next(), options));
}
