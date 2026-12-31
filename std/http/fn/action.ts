// `action`: a function of the server that a page calls to change something, also from a form without JavaScript.
import type { Duration } from "../../time/duration.ts";
import { checkedLimit } from "../../web/body_limit.ts";
import type { Ctx } from "../../web/context.ts";
import { limiter } from "../../web/rate_limit.ts";
import { checkOrigin, checkToken, CSRF_FIELD, CSRF_HEADER } from "./csrf.ts";
import { AnyAction, type AnyQuery, checkMethod, empty } from "./function.ts";
import { type Fields, fieldsOfBody, textOfBody } from "./input.ts";
import { back, invalidateAfter, Redirection } from "./redirect.ts";
import { Wire } from "./wire.ts";

/** The limits of an `action`, and what is old after it. */
export interface ActionOptions {
  /** The queries whose outputs are old after the action, or `page` for all those of the page. */
  invalidates?: AnyQuery[] | "page";
  /** Whether a request needs the CSRF token, which is so by default. */
  csrf?: boolean;
  /** The most bytes of the body of a request, in place of `limits.body`. */
  bodyLimit?: i64;
  /** How many requests a client may make in a time, as with the middleware `rateLimit`. */
  rateLimit?: { limit: i32; window: Duration };
}

type Run<I, O> = (ctx: Ctx, input: I) => O | Promise<O>;

/** Whether the request comes from a form without JavaScript, whose answer is a page. */
export function isOfPage(ctx: Ctx): boolean {
  return (ctx.headers.get("accept") ?? "").includes("text/html");
}

/** The fields of the form that the request brings, if it is one, once its CSRF token is known to be right. */
export async function received(ctx: Ctx, isProtected: boolean): Promise<Fields | undefined> {
  if (isProtected) {
    checkOrigin(ctx);
  }
  const header = ctx.headers.get(CSRF_HEADER) ?? "";
  const fields = await fieldsOfBody(ctx);
  if (isProtected) {
    checkToken(ctx, header === "" ? fields?.get(CSRF_FIELD) : header);
  }
  return fields?.without(CSRF_FIELD);
}

/**
 * A function of the server that changes something and that a page calls.
 * @example
 * ```ts
 * const rename = action(async (_ctx, input: { id: i32; name: string }) => input.name.trim());
 * async function handler(ctx: Ctx): Promise<string> {
 *   return await rename.call(ctx, { id: 1, name: " Ada " });
 * }
 * ```
 */
export class Action<I, O> extends AnyAction {
  readonly kind = "action";
  readonly wire$ = new Wire<I, O>();
  readonly #run: Run<I, O>;
  readonly #options: ActionOptions;
  readonly #bodyLimit: i64 | undefined;
  readonly #take: ((ctx: Ctx) => void) | undefined;

  constructor(run: Run<I, O>, options: ActionOptions) {
    super(options.csrf ?? true);
    this.#run = run;
    this.#options = options;
    const { bodyLimit, rateLimit } = options;
    this.#bodyLimit = bodyLimit === undefined ? undefined : checkedLimit(bodyLimit);
    this.#take = rateLimit === undefined ? undefined : limiter(rateLimit);
  }

  /** Calls the function in the server, without a request. */
  async call(ctx: Ctx, input: I): Promise<O> {
    return await this.#run(ctx, input);
  }

  /** What it left for the page of `ctx`: only a `formAction` leaves something. */
  left$(_ctx: Ctx): { readonly value: O } | undefined {
    return undefined;
  }

  async answer$(ctx: Ctx): Promise<Response> {
    checkMethod(ctx, ["POST"]);
    this.#take?.(ctx);
    if (this.#bodyLimit !== undefined) {
      ctx.limitBody$(this.#bodyLimit);
    }
    const fields = await received(ctx, this.isProtected$);
    const input = fields === undefined
      ? this.wire$.input(await textOfBody(ctx))
      : this.wire$.inputOfFields(fields);
    const isPage = isOfPage(ctx);
    try {
      const output = await this.call(ctx, input);
      invalidateAfter(ctx, this.#options.invalidates, this.invalidates$);
      return isPage ? back(ctx) : answerOf(this.wire$.output(output));
    } catch (error) {
      if (error instanceof Redirection) {
        invalidateAfter(ctx, this.#options.invalidates, this.invalidates$);
        return error.answer(ctx, isPage);
      }
      throw error;
    }
  }
}

/** The answer with the output that `text` has in JSON. */
export function answerOf(text: string | undefined): Response {
  return text === undefined
    ? empty()
    : new Response(text, { headers: [["content-type", "application/json"]] });
}

/**
 * Makes a function of the server that changes something and that a page calls with its types.
 * @example
 * ```ts
 * const like = action((_ctx, input: { post: i32 }) => ({ post: input.post, likes: 1 }), {
 *   invalidates: "page",
 * });
 * ```
 */
export function action<I, O>(
  f: (ctx: Ctx, input: I) => O | Promise<O>,
  options: ActionOptions = {},
): Action<I, O> {
  return new Action(f, options);
}
