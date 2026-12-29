// `stream` (044): a function of the server that gives a page one value after another, in the events of a `text/event-stream`.
import { error as report } from "../../lang/console.ts";
import type { Ctx } from "../../web/context.ts";
import { HttpError } from "../../web/http_error.ts";
import { documentOf } from "./error.ts";
import { checkMethod, ServerFunction, textOf } from "./function.ts";
import { inputOfUrl } from "./input.ts";

const EVENTS = "text/event-stream";
const INTERNAL = 500;
/** How many milliseconds go by without an event until a comment goes, so that no proxy closes the connection. */
const PAUSE = 15_000;
const COMMENT = ":\n\n";

export interface StreamOptions<O> {
  /**
   * The id of a value. The client that connects again sends the one of the last value that it got in `Last-Event-ID`, from
   * which the function goes on.
   */
  id?: (value: O) => string;
}

type Run<I, O> = (ctx: Ctx, input: I) => AsyncIterable<O>;

function event(name: string, data: string): string {
  return `event: ${name}\ndata: ${data}\n\n`;
}

/** The last event of a stream that fails. The client reads only the errors that are for it. */
function failure(error: unknown): string {
  const isKnown = error instanceof HttpError && error.expose;
  if (!isKnown) {
    report(error);
  }
  return event("fail", documentOf(isKnown ? error : new HttpError(INTERNAL)));
}

/** The events of the values of `source`. */
class Events<O> {
  readonly #source: AsyncIterator<O>;
  readonly #id: ((value: O) => string) | undefined;
  readonly #encoder = new TextEncoder();
  #timer: ReturnType<typeof setInterval> | undefined = undefined;
  /** Whether nobody reads the events any more. */
  #isLeft = false;

  constructor(source: AsyncIterable<O>, id: ((value: O) => string) | undefined) {
    this.#source = source[Symbol.asyncIterator]();
    this.#id = id;
  }

  /** Starts the comments, which start again after each value. */
  start(controller: ReadableStreamDefaultController<Uint8Array>): void {
    clearInterval(this.#timer);
    this.#timer = setInterval(
      () => {
        // A client that is late has something to read.
        if ((controller.desiredSize ?? 0) > 0) {
          controller.enqueue(this.#encoder.encode(COMMENT));
        }
      },
      PAUSE,
    );
  }

  async pull(controller: ReadableStreamDefaultController<Uint8Array>): Promise<void> {
    let last: string;
    try {
      const next = await this.#source.next();
      if (this.#isLeft) {
        return;
      }
      if (next.done !== true) {
        controller.enqueue(this.#encoder.encode(this.#eventOf(next.value)));
        this.start(controller);
        return;
      }
      last = event("end", "");
    } catch (error) {
      last = failure(error);
    }
    if (this.#isLeft) {
      return;
    }
    clearInterval(this.#timer);
    controller.enqueue(this.#encoder.encode(last));
    controller.close();
  }

  /** The client has left. */
  async cancel(): Promise<void> {
    this.#isLeft = true;
    clearInterval(this.#timer);
    await this.#source.return?.();
  }

  #eventOf(value: O): string {
    // A line break would end the id, and the browser keeps none with a zero.
    const id = this.#id === undefined ? "" : `id: ${this.#id(value).replace(/[\0\r\n]/g, "")}\n`;
    return `${id}data: ${textOf(value) ?? "null"}\n\n`;
  }
}

export class Stream<I, O> extends ServerFunction {
  readonly kind = "stream";
  readonly #run: Run<I, O>;
  readonly #options: StreamOptions<O>;

  constructor(run: Run<I, O>, options: StreamOptions<O>) {
    super();
    this.#run = run;
    this.#options = options;
  }

  async answer$(ctx: Ctx): Promise<Response> {
    checkMethod(ctx, ["GET"]);
    const events = new Events(this.#run(ctx, inputOfUrl<I>(ctx)), this.#options.id);
    const body = new ReadableStream<Uint8Array>({
      start: (controller) => events.start(controller),
      pull: (controller) => events.pull(controller),
      cancel: () => events.cancel(),
    });
    const headers: [string, string][] = [
      ["content-type", EVENTS],
      ["cache-control", "no-store"],
      ["x-accel-buffering", "no"],
    ];
    return new Response(body, { headers });
  }
}

export function stream<I, O>(
  f: (ctx: Ctx, input: I) => AsyncIterable<O>,
  options: StreamOptions<O> = {},
): Stream<I, O> {
  return new Stream(f, options);
}
