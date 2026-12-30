// `sseClient` (035 FR-006): the events of a server, one after another, with their data as a type.
import { HttpClientError } from "../http/client/errors.ts";
import { bodyWithin, leave } from "../http/client/exchange.ts";
import { parsed } from "../json/decode.ts";
import { Duration } from "../time/duration.ts";
import { type Fields, isValid, madeOf } from "../web/native.ts";
import { refine } from "../web/validation_custom.ts";
import { type Came, connected, headersOf, type Incoming } from "./connection.ts";
import type { SseEvent } from "./server.ts";

const OK = 200;
/** The most bytes of the body of an answer that is an error. */
const ERROR_BODY: i64 = 65_536;

/** The headers of a connection to a server of events, and where it goes on from. */
export interface SseClientOptions {
  headers?: [string, string][] | Fields | Headers;
  /** Ends the connection with its reason. */
  signal?: AbortSignal;
  /** The id of the last event that the program has, from which the server goes on. */
  lastEventId?: string;
}

/** The data `text` as a `T`: itself when a `T` may be that text, and else what its JSON says. */
function dataOf<T>(text: string): T {
  return isValid<T>(text, refine) ? madeOf<T>(text, refine) : parsed<T>(text, undefined);
}

function made<T>({ data, type, id }: Came, wait: number | undefined): SseEvent<T> {
  const event: SseEvent<T> = { data: dataOf<T>(data) };
  if (type !== "") {
    event.event = type;
  }
  if (id !== undefined) {
    event.id = id;
  }
  if (wait !== undefined) {
    event.retry = Duration.millis(wait);
  }
  return event;
}

async function opened(url: URL, options: SseClientOptions): Promise<Incoming> {
  const { signal } = options;
  const headers = headersOf(new Headers(options.headers), options.lastEventId ?? "");
  const answer = await connected(url, headers, signal);
  if (answer.events !== undefined) {
    return answer.events;
  }
  if (answer.status === OK) {
    leave(answer.body);
    const error = new TypeError(
      `${answer.url} answered with '${answer.type}', which has no events`,
    );
    error.code = "ERR_SSE_TYPE";
    throw error;
  }
  const body = await bodyWithin(answer.body, ERROR_BODY, signal);
  throw new HttpClientError(answer.status, answer.url, body?.toText() ?? "");
}

/**
 * The events of one answer of `url`, which is asked for when the program asks for the first event. They end with the answer:
 * `lastEventId` goes on from the last one in another call.
 * @example
 * ```ts
 * async function follow(url: string): Promise<void> {
 *   for await (const event of sseClient<{ price: number }>(url)) {
 *     console.log(event.data.price);
 *   }
 * }
 * ```
 */
export async function* sseClient<T>(
  url: string | URL,
  options: SseClientOptions = {},
): AsyncGenerator<SseEvent<T>, void, unknown> {
  const events = await opened(new URL(url), options);
  try {
    let known: number | undefined;
    let came = await events.next(options.signal);
    while (came !== undefined) {
      const { wait } = events.said();
      yield made<T>(came, wait === known ? undefined : wait);
      known = wait;
      came = await events.next(options.signal);
    }
  } finally {
    events.leave();
  }
}
