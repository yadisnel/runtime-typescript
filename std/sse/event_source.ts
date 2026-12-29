// `EventSource` of the HTML standard (035 FR-005, FR-006), over the client of `rt:http`.
import {
  clientCall,
  LAST_EVENT,
  LEAVE_EVENTS,
  NEXT_EVENT,
  OPEN_EVENTS,
} from "../http/client/calls.ts";
import { type HttpClient, httpClient, openedFrom } from "../http/client/client.ts";
import { leave } from "../http/client/exchange.ts";
import { waitUnless } from "../net/aborts.ts";
import { answered, answeredNow, doneNow } from "../net/calls.ts";
import { NetError } from "../net/errors.ts";
import { numberOf } from "../net/native.ts";
import { fire, Handler, unattended } from "../net/targets.ts";
import type { Fields } from "../web/native.ts";

interface EventSourceInit {
  withCredentials?: boolean;
  headers?: [string, string][] | Fields | Headers;
}

/** The milliseconds before another connection, until the server says others. */
const RECONNECTION = 3000;
const OK = 200;
const STREAM = "text/event-stream";

let client: HttpClient | undefined;

/** The client of the sources of this core. They connect again by themselves. */
function ofSources(): HttpClient {
  client ??= httpClient({ allowPrivate: true, retry: { attempts: 1 } });
  return client;
}

/** The type of an answer without its parameters. */
function essenceOf(type: string | null): string {
  return (type ?? "").split(";")[0]?.trim().toLowerCase() ?? "";
}

export class EventSource extends EventTarget {
  static readonly CONNECTING = 0;
  static readonly OPEN = 1;
  static readonly CLOSED = 2;
  readonly CONNECTING = 0;
  readonly OPEN = 1;
  readonly CLOSED = 2;

  readonly withCredentials: boolean;
  readonly #url: URL;
  readonly #headers: Headers;
  readonly #over = new AbortController();
  readonly #onopen: Handler<Event> = new Handler<Event>(this, "open");
  readonly #onmessage: Handler<MessageEvent<string>> = new Handler<MessageEvent<string>>(
    this,
    "message",
  );
  readonly #onerror: Handler<Event> = new Handler<Event>(this, "error");
  #state = 0;
  #wait = RECONNECTION;
  #lastId = "";

  constructor(url: string | URL, init: EventSourceInit = {}) {
    super();
    const parsed = URL.parse(url);
    if (parsed === null) {
      throw new DOMException(`${url} is not a URL`, "SyntaxError");
    }
    this.#url = parsed;
    this.withCredentials = init.withCredentials ?? false;
    this.#headers = new Headers(init.headers);
    this.#headers.set("accept", STREAM);
    this.#headers.set("cache-control", "no-store");
    unattended(this.#run());
  }

  get url(): string {
    return this.#url.href;
  }

  get readyState(): number {
    return this.#state;
  }

  get onopen(): ((event: Event) => void) | null {
    return this.#onopen.given;
  }

  set onopen(handler: ((event: Event) => void) | null) {
    this.#onopen.given = handler;
  }

  get onmessage(): ((event: MessageEvent<string>) => void) | null {
    return this.#onmessage.given;
  }

  set onmessage(handler: ((event: MessageEvent<string>) => void) | null) {
    this.#onmessage.given = handler;
  }

  get onerror(): ((event: Event) => void) | null {
    return this.#onerror.given;
  }

  set onerror(handler: ((event: Event) => void) | null) {
    this.#onerror.given = handler;
  }

  /** Ends the source: it gives no event more. */
  close(): void {
    this.#state = EventSource.CLOSED;
    this.#over.abort();
  }

  /** Connects until the program or an answer that is no stream ends the source. */
  async #run(): Promise<void> {
    while (this.#state !== EventSource.CLOSED) {
      const isStream = await this.#connect();
      if (this.#state === EventSource.CLOSED) {
        return;
      }
      this.#state = isStream ? EventSource.CONNECTING : EventSource.CLOSED;
      fire(this, new Event("error"));
      if (!isStream) {
        return;
      }
      try {
        await waitUnless(this.#wait, this.#over.signal);
      } catch {
        return;
      }
    }
  }

  /** Reads the events of a connection until its end; `false` when its answer is no stream of events. */
  async #connect(): Promise<boolean> {
    const headers = new Headers(this.#headers);
    if (this.#lastId !== "") {
      headers.set("last-event-id", this.#lastId);
    }
    const { signal } = this.#over;
    try {
      const { answer, url } = await openedFrom(ofSources(), this.#url, { headers, signal });
      if (answer.status !== OK || essenceOf(answer.headers.get("content-type")) !== STREAM) {
        leave(answer.body);
        return false;
      }
      const call = answeredNow(clientCall(OPEN_EVENTS).number(answer.body));
      const events = call.numberAt(0);
      call.end();
      await this.#read(events, new URL(url).origin);
    } catch (error) {
      // After a connection that failed there is another one, and the end of the source stops this one.
      if (!(error instanceof NetError) && this.#state !== EventSource.CLOSED) {
        throw error;
      }
    }
    return true;
  }

  async #read(events: i64, origin: string): Promise<void> {
    if (this.#state === EventSource.CLOSED) {
      doneNow(clientCall(LEAVE_EVENTS).number(events));
      return;
    }
    this.#state = EventSource.OPEN;
    fire(this, new Event("open"));
    try {
      while (await this.#next(events, origin)) {
        // `#next` has given the event.
      }
    } finally {
      this.#keep(events);
      doneNow(clientCall(LEAVE_EVENTS).number(events));
    }
  }

  /** Gives the next event to the listeners; `false` at the end of the stream. */
  async #next(events: i64, origin: string): Promise<boolean> {
    const call = await answered(clientCall(NEXT_EVENT).number(events), this.#over.signal);
    const isThere = call.numberAt(0) === 1;
    const [data, type] = [call.textAt(0), call.textAt(1)];
    const lastId = call.numberAt(1) === 1 ? call.textAt(2) : this.#lastId;
    call.end();
    if (isThere) {
      this.#lastId = lastId;
      const name = type === "" ? "message" : type;
      fire(this, new MessageEvent<string>(name, { data, origin, lastEventId: lastId }));
    }
    return isThere && this.#state !== EventSource.CLOSED;
  }

  /** Keeps what the stream said for the next connection, also without an event. */
  #keep(events: i64): void {
    const call = clientCall(LAST_EVENT).number(events);
    call.now();
    if (!call.hasFailed) {
      const wait = call.numberAt(1);
      this.#wait = wait < 0 ? this.#wait : numberOf(wait);
      this.#lastId = call.numberAt(0) === 1 ? call.textAt(0) : this.#lastId;
    }
    call.end();
  }
}
