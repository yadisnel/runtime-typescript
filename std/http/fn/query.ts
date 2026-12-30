// `query` (044): a function of the server that a page calls to read something.
import { blake3 } from "../../crypto/hash.ts";
import type { Duration } from "../../time/duration.ts";
import type { Ctx } from "../../web/context.ts";
import { AnyQuery, type AnyAction, checkMethod, empty } from "./function.ts";
import { textOfBody, textOfUrl } from "./input.ts";
import { Redirection } from "./redirect.ts";
import { Wire } from "./wire.ts";

const NOT_MODIFIED = 304;
const TAG_BYTES = 16;
const NO_STORE = "no-store";

/** How long the client keeps the outputs of a `query`. */
export interface QueryOptions {
  /** How long the browser uses an output without asking again; `no-store` when it keeps none. */
  cache?: Duration | "no-store";
  /** The actions after which the outputs that the client has are old. */
  invalidatedBy?: AnyAction[];
}

type Run<I, O> = (ctx: Ctx, input: I) => O | Promise<O>;

/** The header of the cache. Without `cache` the browser asks each time whether its output is still the same. */
function cacheControl(cache: Duration | "no-store" | undefined): string {
  if (cache === undefined) {
    return "private, no-cache";
  }
  return typeof cache === "string"
    ? cache
    : `private, max-age=${Math.floor(cache.totalMillis() / 1000)}`;
}

/** Whether the header `If-None-Match` has `tag`. */
function isKnown(header: string | null, tag: string): boolean {
  const tags = (header ?? "").split(",").map((one) => one.trim().replace(/^W\//, ""));
  return tags.includes(tag) || tags.includes("*");
}

/**
 * A function of the server that reads something and that a page calls.
 * @example
 * ```ts
 * const users = query(async (_ctx, input: { page: i32 }) => [`page ${input.page}`]);
 * async function handler(ctx: Ctx): Promise<string[]> {
 *   return await users.call(ctx, { page: 1 });
 * }
 * ```
 */
export class Query<I, O> extends AnyQuery {
  readonly kind = "query";
  readonly wire$ = new Wire<I, O>();
  readonly #run: Run<I, O>;
  readonly #cache: string;

  constructor(run: Run<I, O>, options: QueryOptions) {
    super(options.invalidatedBy ?? []);
    this.#run = run;
    this.#cache = cacheControl(options.cache);
  }

  /** Calls the function in the server, without a request. */
  async call(ctx: Ctx, input: I): Promise<O> {
    return await this.#run(ctx, input);
  }

  async answer$(ctx: Ctx): Promise<Response> {
    checkMethod(ctx, ["GET", "HEAD", "POST"]);
    const isLong = ctx.method === "POST";
    const input = this.wire$.input(isLong ? await textOfBody(ctx) : textOfUrl(ctx));
    let output: O;
    try {
      output = await this.call(ctx, input);
    } catch (error) {
      if (error instanceof Redirection) {
        return error.answer(ctx, false);
      }
      throw error;
    }
    const text = this.wire$.output(output);
    // The answer of a `POST` is for no cache.
    const cache = isLong ? NO_STORE : this.#cache;
    if (text === undefined) {
      return empty([["cache-control", cache]]);
    }
    const tag = `"${blake3(text, { length: TAG_BYTES }).toBase64(true)}"`;
    const headers: [string, string][] = [["etag", tag], ["cache-control", cache]];
    if (!isLong && isKnown(ctx.headers.get("if-none-match"), tag)) {
      return new Response(null, { status: NOT_MODIFIED, headers });
    }
    return new Response(text, { headers: [["content-type", "application/json"], ...headers] });
  }
}

/**
 * Makes a function of the server that reads something, whose result can be kept.
 * @example
 * ```ts
 * import { Duration } from "rt:time";
 * const prices = query(async (_ctx, input: { sku: string }) => ({ sku: input.sku, price: 10 }), {
 *   cache: Duration.seconds(30),
 * });
 * ```
 */
export function query<I, O>(
  f: (ctx: Ctx, input: I) => O | Promise<O>,
  options: QueryOptions = {},
): Query<I, O> {
  return new Query(f, options);
}
