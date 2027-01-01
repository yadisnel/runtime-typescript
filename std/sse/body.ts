// An answer with the events of a source: the values one by one, the comments that keep the connection, and
// what goes last. `sse` and the `stream` of the server functions use it.
import type { Ctx } from "../web/context.ts";
import { unattended } from "../web/unattended.ts";

export const STREAM_TYPE = "text/event-stream";
/** How many milliseconds go by without an event until a comment goes, so that no proxy closes the connection. */
export const PAUSE = 15_000;
const COMMENT = ":\n\n";
/** The last event when the server ends: the client connects again, and another process answers. */
const SHUTDOWN = eventOf({ event: "shutdown", data: "" });

/** The fields of an event, in texts. */
interface EventFields {
  readonly data: string;
  readonly event?: string | undefined;
  readonly id?: string | undefined;
  /** In milliseconds. */
  readonly retry?: number | undefined;
}

/** `value` in one line, for a break would end its field. A client keeps no id with a zero. */
function inLine(value: string): string {
  return value.replace(/[\0\r\n]/g, "");
}

/** The text of an event. Each line of its data goes in a field of its own. */
export function eventOf({ data, event, id, retry }: EventFields): string {
  const lines: string[] = [];
  if (event !== undefined) {
    lines.push(`event: ${inLine(event)}\n`);
  }
  if (id !== undefined) {
    lines.push(`id: ${inLine(id)}\n`);
  }
  if (retry !== undefined) {
    lines.push(`retry: ${retry}\n`);
  }
  for (const line of data.split(/\r\n|\r|\n/)) {
    lines.push(`data: ${line}\n`);
  }
  return `${lines.join("")}\n`;
}

/** How the values of a source go to the client. */
interface EventWriter<V> {
  /** What goes before the first value. */
  readonly first: string;
  /** The milliseconds without an event until a comment goes. */
  readonly pause: number;
  /** The event of a value. */
  write(value: V): string;
  /** What goes after the last value. */
  end(): string;
  /** What goes last when the source fails. */
  fail(error: unknown): string;
}

class Events<V> {
  readonly #source: AsyncIterator<V>;
  readonly #writer: EventWriter<V>;
  readonly #encoder = new TextEncoder();
  #timer: ReturnType<typeof setInterval> | undefined = undefined;
  /** Whether nobody waits for an event more. */
  #isOver = false;

  constructor(source: AsyncIterable<V>, writer: EventWriter<V>) {
    this.#source = source[Symbol.asyncIterator]();
    this.#writer = writer;
  }

  start(controller: ReadableStreamDefaultController<Uint8Array>): void {
    this.#give(controller, this.#writer.first);
    this.#wait(controller);
  }

  /** Starts the comments, which start again after each value. */
  #wait(controller: ReadableStreamDefaultController<Uint8Array>): void {
    clearInterval(this.#timer);
    this.#timer = setInterval(
      () => {
        // A client that is late has something to read.
        if ((controller.desiredSize ?? 0) > 0) {
          this.#give(controller, COMMENT);
        }
      },
      this.#writer.pause,
    );
  }

  #give(controller: ReadableStreamDefaultController<Uint8Array>, text: string): void {
    if (text !== "") {
      controller.enqueue(this.#encoder.encode(text));
    }
  }

  async pull(controller: ReadableStreamDefaultController<Uint8Array>): Promise<void> {
    let last: string;
    let hasMore = false;
    try {
      const next = await this.#source.next();
      if (this.#isOver) {
        return;
      }
      if (next.done !== true) {
        hasMore = true;
        this.#give(controller, this.#writer.write(next.value));
        this.#wait(controller);
        return;
      }
      last = this.#writer.end();
    } catch (error) {
      // An error after the end is of nobody's event, and it goes to the log all the same.
      last = this.#writer.fail(error);
    }
    this.#end(controller, last);
    if (hasMore) {
      // A value that cannot be written ends the source, as leaving a loop over it does.
      await this.#source.return?.();
    }
  }

  #end(controller: ReadableStreamDefaultController<Uint8Array>, last: string): void {
    if (!this.#isOver) {
      this.#isOver = true;
      clearInterval(this.#timer);
      this.#give(controller, last);
      controller.close();
    }
  }

  /** The server ends: the client gets its last event at once, and the source stops. */
  async shutDown(controller: ReadableStreamDefaultController<Uint8Array>): Promise<void> {
    if (!this.#isOver) {
      this.#end(controller, SHUTDOWN);
      await this.#source.return?.();
    }
  }

  /** The client has left. */
  async cancel(): Promise<void> {
    this.#isOver = true;
    clearInterval(this.#timer);
    await this.#source.return?.();
  }
}

/** An answer whose body has the events of `source`, as `writer` writes them. */
export function answerOf<V>(ctx: Ctx, source: AsyncIterable<V>, writer: EventWriter<V>): Response {
  const events = new Events(source, writer);
  const body = new ReadableStream<Uint8Array>({
    start: (controller) => {
      events.start(controller);
      ctx.onDrain$(() => unattended(events.shutDown(controller)));
    },
    pull: (controller) => events.pull(controller),
    cancel: () => events.cancel(),
  });
  const headers: [string, string][] = [
    ["content-type", STREAM_TYPE],
    ["cache-control", "no-store"],
    // A proxy of nginx would keep the events until it has many.
    ["x-accel-buffering", "no"],
  ];
  return new Response(body, { headers });
}
