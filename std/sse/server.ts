// `sse`: the events that a handler sends.
import { error as report } from "../lang/console.ts";
import type { Duration } from "../time/duration.ts";
import type { Ctx } from "../web/context.ts";
import { HttpError } from "../web/http_error.ts";
import { isClientLeft } from "../web/left.ts";
import { answerOf, eventOf, PAUSE } from "./body.ts";

/** The names that an `SseEvent` may have. An object with another one is data. */
const FIELDS = ["data", "event", "id", "retry"];

/** An event. */
export interface SseEvent<T> {
  /** A text goes as it is, and any other value in JSON. */
  data: T;
  /** The type of the event for the listeners: `message` by default. */
  event?: string;
  /** What the client sends in `Last-Event-ID` when it connects again. */
  id?: string;
  /** How long the client waits before it connects again. */
  retry?: Duration;
}

/** How an answer sends its events. */
export interface SseOptions<T> {
  /** How long the client waits before it connects again. */
  retry?: Duration;
  /** The time without an event until a comment goes: 15 seconds by default. */
  heartbeat?: Duration;
  /** The text of the data of a value. */
  serialize?: (v: T) => string;
}

function millisOf(time: Duration): number {
  return Math.trunc(time.totalMillis());
}

/** Whether `value` is an event, and not the data of one. */
function isEvent<T>(value: SseEvent<T> | T): value is SseEvent<T> {
  return typeof value === "object" &&
    value !== null &&
    "data" in value &&
    Object.keys(value).every((name) => FIELDS.includes(name));
}

function dataOf<T>(value: T, serialize: ((v: T) => string) | undefined): string {
  if (serialize !== undefined) {
    return serialize(value);
  }
  if (typeof value === "string") {
    return value;
  }
  return value === undefined ? "null" : JSON.stringify(value) ?? "null";
}

/** The event of a source that fails. The client reads the message only when it is for it. */
function failure(error: unknown): string {
  const isKnown = error instanceof HttpError && error.expose;
  if (!isKnown && !isClientLeft(error)) {
    report(error);
  }
  return eventOf({ event: "error", data: isKnown ? error.message : "" });
}

/**
 * An answer with an event for each value of `source`. The events stop when the client leaves.
 * @example
 * ```ts
 * import type { Ctx } from "rt:http";
 * async function* ticks(): AsyncGenerator<{ tick: number }> {
 *   yield { tick: 1 };
 *   yield { tick: 2 };
 * }
 * export function GET(ctx: Ctx): Response {
 *   return sse(ctx, ticks());
 * }
 * ```
 */
export function sse<T>(
  ctx: Ctx,
  source: AsyncIterable<SseEvent<T> | T>,
  { retry, heartbeat, serialize }: SseOptions<T> = {},
): Response {
  const pause = heartbeat === undefined ? PAUSE : millisOf(heartbeat);
  if (pause < 1) {
    throw new RangeError("The heartbeat of a stream of events is of a millisecond at least");
  }
  return answerOf<SseEvent<T> | T>(ctx, source, {
    first: retry === undefined ? "" : `retry: ${millisOf(retry)}\n\n`,
    pause,
    write: (value) => {
      if (!isEvent(value)) {
        return eventOf({ data: dataOf(value, serialize) });
      }
      const { data, event, id, retry: wait } = value;
      return eventOf({
        data: dataOf(data, serialize),
        event,
        id,
        retry: wait === undefined ? undefined : millisOf(wait),
      });
    },
    end: () => "",
    fail: failure,
  });
}
