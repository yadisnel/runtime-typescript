// How a program opens the events of a server.
import {
  clientCall,
  LAST_EVENT,
  LEAVE_EVENTS,
  NEXT_EVENT,
  OPEN_EVENTS,
} from "../http/client/calls.ts";
import { type HttpClient, httpClient, openedFrom } from "../http/client/client.ts";
import { answered, answeredNow, doneNow } from "../net/calls.ts";
import { numberOf } from "../net/native.ts";
import { STREAM_TYPE } from "./body.ts";

const OK = 200;

let client: HttpClient | undefined;

/** The client of the sources of this core, which does not try again by itself. */
function ofSources(): HttpClient {
  client ??= httpClient({ allowPrivate: true, retry: { attempts: 1 } });
  return client;
}

/** The type of an answer without its parameters. */
function essenceOf(type: string | null): string {
  return (type ?? "").split(";")[0]?.trim().toLowerCase() ?? "";
}

/** An event that has come. */
export interface Came {
  readonly data: string;
  /** Empty for `message`. */
  readonly type: string;
  /** The id that came with it, or since the event before. */
  readonly id: string | undefined;
}

/** What a stream has said for the next connection. */
interface Said {
  /** The milliseconds to wait. */
  readonly wait: number | undefined;
  readonly id: string | undefined;
}

/** The events of an answer. Whoever opens them leaves them. */
export class Incoming {
  readonly #id: i64;

  constructor(id: i64) {
    this.#id = id;
  }

  /** The next event; nothing at the end. */
  async next(signal: AbortSignal | undefined): Promise<Came | undefined> {
    const call = await answered(clientCall(NEXT_EVENT).number(this.#id), signal);
    const isThere = call.numberAt(0) === 1;
    const id = call.numberAt(1) === 1 ? call.textAt(2) : undefined;
    const came = isThere ? { data: call.textAt(0), type: call.textAt(1), id } : undefined;
    call.end();
    return came;
  }

  /** What the stream has said until now, also without an event. */
  said(): Said {
    const call = clientCall(LAST_EVENT).number(this.#id);
    call.now();
    const wait: i64 = call.hasFailed ? -1 : call.numberAt(1);
    const said = {
      wait: wait < 0 ? undefined : numberOf(wait),
      id: !call.hasFailed && call.numberAt(0) === 1 ? call.textAt(0) : undefined,
    };
    call.end();
    return said;
  }

  leave(): void {
    doneNow(clientCall(LEAVE_EVENTS).number(this.#id));
  }
}

/** What a server answered to who wants its events. */
interface Connected {
  readonly status: i32;
  /** The type of the answer, without its parameters. */
  readonly type: string;
  /** Where the answer comes from. */
  readonly url: string;
  /** The number of the body, when it has no events. */
  readonly body: i64;
  /** The events, when it has them. */
  readonly events: Incoming | undefined;
}

/** The value of a header with the bytes of `text` in UTF-8, each one a character. */
function utf8Of(text: string): string {
  return Array.from(new TextEncoder().encode(text), (byte) => String.fromCharCode(byte)).join("");
}

/** The headers of a request of events, after the event `lastId`. */
export function headersOf(given: Headers, lastId: string): Headers {
  const headers = new Headers(given);
  headers.set("accept", STREAM_TYPE);
  headers.set("cache-control", "no-store");
  if (lastId !== "") {
    headers.set("last-event-id", utf8Of(lastId));
  }
  return headers;
}

export async function connected(
  target: URL,
  headers: Headers,
  signal: AbortSignal | undefined,
): Promise<Connected> {
  const init = signal === undefined ? { headers } : { headers, signal };
  const { answer, url } = await openedFrom(ofSources(), target, init);
  const { status, body } = answer;
  const type = essenceOf(answer.headers.get("content-type"));
  if (status !== OK || type !== STREAM_TYPE) {
    return { status, type, url, body, events: undefined };
  }
  const call = answeredNow(clientCall(OPEN_EVENTS).number(body));
  const events = new Incoming(call.numberAt(0));
  call.end();
  return { status, type, url, body, events };
}
