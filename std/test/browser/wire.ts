// The messages of the two protocols of the browsers: JSON over a WebSocket, a command with a number and its
// answer with the same one, and the events between them.

import { type JsonValue, pointed, valueOf } from "../../json/value.ts";
import { type ClientSocket, connect } from "../../ws/client.ts";
import { browserError } from "../errors.ts";
import { numberAt, textAt } from "../found.ts";

interface Waiting {
  readonly method: string;
  readonly resolve: (answer: JsonValue) => void;
  readonly reject: (error: Error) => void;
}

/** What an event says: its name, its content and the target that it is of. */
type Heard = (method: string, params: JsonValue, session: string) => void;

/** The most bytes of a message: the screenshot of a long page has some tens of millions. */
const MOST = 268_435_456;

/** The connection with a browser. */
export class Wire {
  readonly #socket: ClientSocket;
  readonly #waiting = new Map<number, Waiting>();
  /** Why the browser ended, with what it wrote. */
  readonly #why: () => Promise<string>;
  readonly #listeners: Heard[] = [];
  #count = 0;
  #end: Error | undefined;
  /** What reads the messages, until the browser ends. */
  readonly #listening: Promise<void>;

  private constructor(socket: ClientSocket, why: () => Promise<string>) {
    this.#socket = socket;
    this.#why = why;
    this.#listening = this.#listen();
  }

  static async open(address: string, why: () => Promise<string>): Promise<Wire> {
    return new Wire(await connect(address, { maxMessage: MOST, compress: false }), why);
  }

  get hasEnded(): boolean {
    return this.#end !== undefined;
  }

  /** Waits until the browser ends. */
  async ended(): Promise<void> {
    await this.#listening;
  }

  /** Calls `heard` with each event from now on. */
  onEvent(heard: Heard): void {
    this.#listeners.push(heard);
  }

  /** Sends a command and gives its result. `session` is the target of the Chrome DevTools Protocol. */
  async send<P>(method: string, params: P, session: string = ""): Promise<JsonValue> {
    if (this.#end !== undefined) {
      throw this.#end;
    }
    this.#count += 1;
    const id = this.#count;
    const { promise, resolve, reject } = Promise.withResolvers<JsonValue>();
    this.#waiting.set(id, { method, resolve, reject });
    const target = session === "" ? "" : `,"sessionId":${JSON.stringify(session)}`;
    const text = `{"id":${id},"method":${JSON.stringify(method)},"params":${JSON.stringify(params)}${target}}`;
    // When the browser is not there, the loop that reads says why.
    await Promise.allSettled([this.#socket.send(text)]);
    return await promise;
  }

  async #listen(): Promise<void> {
    // The end of the browser is told with what it wrote.
    await Promise.allSettled([this.#readAll()]);
    const error = browserError(await this.#why());
    this.#end = error;
    for (const waiting of this.#waiting.values()) {
      waiting.reject(error);
    }
    this.#waiting.clear();
  }

  async #readAll(): Promise<void> {
    for await (const message of this.#socket) {
      if (typeof message === "string") {
        this.#read(valueOf(message));
      }
    }
  }

  #read(message: JsonValue): void {
    const id = numberAt(message, "/id");
    if (id === 0) {
      const params = pointed(message, "/params") ?? null;
      for (const heard of this.#listeners) {
        heard(textAt(message, "/method"), params, textAt(message, "/sessionId"));
      }
      return;
    }
    const waiting = this.#waiting.get(id);
    if (waiting === undefined) {
      return;
    }
    this.#waiting.delete(id);
    const error = pointed(message, "/error");
    if (error === undefined) {
      waiting.resolve(pointed(message, "/result") ?? null);
      return;
    }
    // The error is an object in one protocol, and a code beside its text in the other.
    const text = textAt(message, "/error/message") || textAt(message, "/message");
    waiting.reject(browserError(`${waiting.method}: ${text}`));
  }
}
