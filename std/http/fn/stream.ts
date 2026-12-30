// `stream` (044): a function of the server that gives a page one value after another, in the events of a `text/event-stream`.
import { error as report } from "../../lang/console.ts";
import { answerOf, eventOf, PAUSE } from "../../sse/body.ts";
import type { Ctx } from "../../web/context.ts";
import { HttpError } from "../../web/http_error.ts";
import { documentOf } from "./error.ts";
import { checkMethod, ServerFunction } from "./function.ts";
import { textOfUrl } from "./input.ts";
import { Wire } from "./wire.ts";

const INTERNAL = 500;

/** The ids of the values of a `stream`, for the clients that connect again. */
export interface StreamOptions<O> {
  /**
   * The id of a value. The client that connects again sends the one of the last value that it got in `Last-Event-ID`, from
   * which the function goes on.
   */
  id?: (value: O) => string;
}

type Run<I, O> = (ctx: Ctx, input: I) => AsyncIterable<O>;

/** The last event of a stream that fails. The client reads only the errors that are for it. */
function failure(error: unknown): string {
  const isKnown = error instanceof HttpError && error.expose;
  if (!isKnown) {
    report(error);
  }
  const document = documentOf(isKnown ? error : new HttpError(INTERNAL));
  return eventOf({ event: "fail", data: document });
}

/**
 * A function of the server that sends its values one by one.
 * @example
 * ```ts
 * const ticks: Stream<{ count: i32 }, i32> = stream(async function* (_ctx, input: { count: i32 }) {
 *   for (let at: i32 = 0; at < input.count; at += 1) {
 *     yield at;
 *   }
 * });
 * ```
 */
export class Stream<I, O> extends ServerFunction {
  readonly kind = "stream";
  readonly wire$ = new Wire<I, O>();
  readonly #run: Run<I, O>;
  readonly #options: StreamOptions<O>;

  constructor(run: Run<I, O>, options: StreamOptions<O>) {
    super();
    this.#run = run;
    this.#options = options;
  }

  /** Calls the function in the server, without a request. */
  values(ctx: Ctx, input: I): AsyncIterable<O> {
    return this.#run(ctx, input);
  }

  async answer$(ctx: Ctx): Promise<Response> {
    checkMethod(ctx, ["GET"]);
    const { id } = this.#options;
    return answerOf(ctx, this.values(ctx, this.wire$.input(textOfUrl(ctx))), {
      first: "",
      pause: PAUSE,
      write: (value) => eventOf({ data: this.wire$.output(value) ?? "null", id: id?.(value) }),
      end: () => eventOf({ event: "end", data: "" }),
      fail: failure,
    });
  }
}

/**
 * Makes a function of the server that sends its values one by one, as they come.
 * @example
 * ```ts
 * const countdown = stream(async function* (_ctx, input: { from: i32 }) {
 *   for (let left = input.from; left > 0; left -= 1) {
 *     yield left;
 *   }
 * });
 * ```
 */
export function stream<I, O>(
  f: (ctx: Ctx, input: I) => AsyncIterable<O>,
  options: StreamOptions<O> = {},
): Stream<I, O> {
  return new Stream(f, options);
}
