// `EventSource` of the HTML standard, over the client of `rt:http`.
import { leave } from "../http/client/exchange.ts";
import { waitUnless } from "../net/aborts.ts";
import { NetError } from "../net/errors.ts";
import { fire, Handler } from "../net/targets.ts";
import type { Fields } from "../web/native.ts";
import { unattended } from "../web/unattended.ts";
import { connected, headersOf, type Incoming } from "./connection.ts";

interface EventSourceInit {
  withCredentials?: boolean;
  headers?: [string, string][] | Fields | Headers;
}

/** The milliseconds before another connection, until the server says others. */
const RECONNECTION = 3000;

/**
 * The client of server-sent events that browsers have, which connects again by itself.
 * @example
 * ```ts
 * function follow(url: string): EventSource {
 *   const source = new EventSource(url);
 *   source.onmessage = (event) => console.log(event.data);
 *   return source;
 * }
 * ```
 */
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
    unattended(this.#run());
  }

  get [Symbol.toStringTag](): string {
    return "EventSource";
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
    if (this.#url.protocol !== "http:" && this.#url.protocol !== "https:") {
      return false;
    }
    const headers = headersOf(this.#headers, this.#lastId);
    try {
      const { body, events, url } = await connected(this.#url, headers, this.#over.signal);
      if (events === undefined) {
        leave(body);
        return false;
      }
      await this.#read(events, new URL(url).origin);
    } catch (error) {
      // After a connection that failed there is another one, and the end of the source stops this one.
      if (!(error instanceof NetError) && this.#state !== EventSource.CLOSED) {
        throw error;
      }
    }
    return true;
  }

  async #read(events: Incoming, origin: string): Promise<void> {
    if (this.#state === EventSource.CLOSED) {
      events.leave();
      return;
    }
    this.#state = EventSource.OPEN;
    fire(this, new Event("open"));
    try {
      while (await this.#next(events, origin)) {
        // `#next` has given the event.
      }
    } finally {
      // What the stream said is for the next connection, also without an event.
      const { wait, id } = events.said();
      this.#wait = wait ?? this.#wait;
      this.#lastId = id ?? this.#lastId;
      events.leave();
    }
  }

  /** Gives the next event to the listeners; `false` at the end of the stream. */
  async #next(events: Incoming, origin: string): Promise<boolean> {
    const came = await events.next(this.#over.signal);
    // One that came just before `close` is given to nobody.
    if (came !== undefined && this.#state !== EventSource.CLOSED) {
      this.#lastId = came.id ?? this.#lastId;
      const { data, type } = came;
      const init = { data, origin, lastEventId: this.#lastId };
      fire(this, new MessageEvent<string>(type === "" ? "message" : type, init));
    }
    return came !== undefined && this.#state !== EventSource.CLOSED;
  }
}
