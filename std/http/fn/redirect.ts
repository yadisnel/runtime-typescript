// `redirect` and `invalidate`: what an action says of the page besides its output.
import type { Ctx, RedirectOptions } from "../../web/context.ts";
import { type AnyQuery, empty } from "./function.ts";

const SEE_OTHER = 303;
const REDIRECT = "x-rt-redirect";
const INVALIDATE = "x-rt-invalidate";
const HOME = "/";

type RedirectStatus = 303 | 307 | 308;

/** What `redirect` throws. */
export class Redirection extends Error {
  readonly #url: string;
  readonly #status: RedirectStatus;
  readonly #options: RedirectOptions;

  constructor(url: string, status: RedirectStatus, options: RedirectOptions) {
    super(`The function redirects to ${url}`);
    this.name = "Redirection";
    this.#url = url;
    this.#status = status;
    this.#options = options;
  }

  /** The answer for a page, or for the client runtime, which `fetch` would not tell where it goes. */
  answer(ctx: Ctx, isPage: boolean): Response {
    const answer = ctx.redirect(this.#url, this.#status, this.#options);
    return isPage ? answer : empty([[REDIRECT, answer.headers.get("location") ?? HOME]]);
  }
}

/**
 * Ends the function and sends the client to `url`, of the host of the request or of one of `options.hosts`.
 * @example
 * ```ts
 * const save = action((_ctx, input: { name: string }) => {
 *   if (input.name === "") redirect("/users/new");
 *   redirect("/users");
 * });
 * ```
 */
export function redirect(
  url: string,
  status: RedirectStatus = SEE_OTHER,
  options: RedirectOptions = {},
): never {
  throw new Redirection(url, status, options);
}

/**
 * Tells the client that the outputs that it has of `queries` are old.
 * @example
 * ```ts
 * const users = query(async (_ctx, input: { page: i32 }) => [`page ${input.page}`]);
 * const add = action((ctx, input: { name: string }) => {
 *   invalidate(ctx, users);
 *   return input.name;
 * });
 * ```
 */
export function invalidate(ctx: Ctx, ...queries: AnyQuery[]): void {
  for (const { name$ } of queries) {
    // Nobody but the server has the output of a query without a name.
    if (name$ !== "") {
      ctx.header(INVALIDATE, name$);
    }
  }
}

function invalidatePage(ctx: Ctx): void {
  ctx.header(INVALIDATE, "page");
}

/** Tells the client what is old after an action: what its options say, and the queries that name it. */
export function invalidateAfter(
  ctx: Ctx,
  own: readonly AnyQuery[] | "page" = [],
  others: readonly AnyQuery[] = [],
): void {
  if (own === "page") {
    invalidatePage(ctx);
  } else {
    invalidate(ctx, ...own, ...others);
  }
}

/** Sends a form without JavaScript back to its page. */
export function back(ctx: Ctx): Response {
  const from = ctx.headers.get("referer") ?? "";
  const to = new URL(ctx.url);
  const page = URL.canParse(from) ? new URL(from) : to;
  if (from === "" || page.host !== to.host) {
    return ctx.redirect(HOME, SEE_OTHER);
  }
  // The browser says the whole path of its page.
  [to.pathname, to.search] = [page.pathname, page.search];
  return ctx.redirect(to, SEE_OTHER);
}
