// `ws.upgrade` (035 FR-001, FR-002, FR-003, FR-007): the WebSockets that the program accepts. The numbers of the calls are
// those of `crates/rt-std-http/src/accepted_calls.rs`, which says what each one takes.
import { Bytes, bytesOver, partOfAny } from "../bytes/bytes.ts";
import type { Call } from "../lang/calls.ts";
import { error as report } from "../lang/console.ts";
import { elementAt, retyped } from "../lang/native.ts";
import { NONE, whole } from "../net/calls.ts";
import { i32, i64 } from "../num/mod.ts";
import { Notify } from "../sync/notify.ts";
import type { Duration } from "../time/duration.ts";
import { done } from "../web/call_bytes.ts";
import type { Ctx } from "../web/context.ts";
import { HttpError } from "../web/http_error.ts";
import { wholeOf } from "../web/native.ts";
import { comesFromHere } from "../web/origin.ts";
import { Response as Answer } from "../web/response.ts";
import type { Served } from "../web/served.ts";
import { checkedProtocols } from "./opening.ts";
import { join, leave } from "./topics.ts";

const UPGRADE: i64 = 25;
const OPEN: i64 = 26;
const NEXT: i64 = 27;
const SEND: i64 = 28;
const CLOSE: i64 = 29;
const PING: i64 = 30;
const BUFFERED: i64 = 31;
const FINISH: i64 = 32;

/** What a message is, in the answer of a call. */
const TEXT = 0;
const BYTES = 1;

/** The most bytes of a message, as those of the body of a request (D-035). */
const MAX_MESSAGE: i64 = 1_048_576;
const MAX_BUFFERED: i64 = 4_194_304;
const SWITCHING = 101;
const FORBIDDEN = 403;
/** The code of the end of a program that fails. */
const FAILED: i32 = 1011;
/** Any site, among the origins. */
const ANY = "*";

/** What the program does with a WebSocket. A handler that throws ends it with 1011. */
export interface SocketHandlers<D> {
  open?: (s: ServerSocket<D>) => void;
  /** Gets the messages one by one: the next one waits for the promise of this one. */
  message?: (s: ServerSocket<D>, data: string | Bytes) => void | Promise<void>;
  /** The end, after all the messages. */
  close?: (s: ServerSocket<D>, code: i32, reason: string) => void;
  /** An error of the other handlers, which goes to the log when there is no `error`. */
  error?: (s: ServerSocket<D>, e: Error) => void;
}

/** The protocols and the limits of a `WebSocket` that the server accepts. */
export interface UpgradeOptions<D> {
  /** The protocols that the program speaks, the preferred one first. */
  protocols?: string[];
  /** The most bytes of a message that comes: 1 MiB by default. */
  maxMessage?: i64;
  /** The most bytes that may wait for a client that does not take them: 4 MiB by default. */
  maxBuffered?: i64;
  /** How long the client may send no message: as long as it wants by default. */
  idleTimeout?: Duration;
  /** Whether to compress the messages for a client that offers it. */
  compress?: boolean;
  /** The other origins whose pages may connect, such as `https://app.example.com`, or `*` for any. */
  origins?: string[];
  /** The first value of `data`. */
  data?: D;
}

/** What comes from the client: a message, or the end. */
interface Came {
  readonly message: string | Bytes | undefined;
  readonly code: i32;
  readonly reason: string;
}

/**
 * A WebSocket that the program accepted. `D` is what the program keeps with it.
 * @example
 * ```ts
 * function greet(socket: ServerSocket<{ name: string }>): void {
 *   socket.send(`hello ${socket.data.name}`);
 * }
 * ```
 */
export class ServerSocket<D = undefined> {
  /** The protocol that the two sides speak, empty for none. */
  readonly protocol: string;
  readonly #served: Served;
  readonly #place: i64;
  readonly #handlers: SocketHandlers<D>;
  #data: D | undefined;
  #hasFailed = false;
  #isOver = false;
  /** How many loops read `messages()`. */
  #readers = 0;
  /** The message that waits for one of them. */
  readonly #handed: (string | Bytes)[] = [];
  readonly #arrived = new Notify();
  readonly #taken = new Notify();
  readonly #topics = new Set<string>();
  readonly #take = (data: string | Bytes): void => this.send(data);

  private constructor(
    served: Served,
    place: i64,
    protocol: string,
    handlers: SocketHandlers<D>,
    data: D | undefined,
  ) {
    this.#served = served;
    this.#place = place;
    this.protocol = protocol;
    this.#handlers = handlers;
    this.#data = data;
  }

  /** The WebSocket of the link at `place`, and what gives the program all that comes, until the end. */
  static accepted$<T>(
    served: Served,
    place: i64,
    protocol: string,
    handlers: SocketHandlers<T>,
    data: T | undefined,
  ): () => Promise<void> {
    const socket = new ServerSocket<T>(served, place, protocol, handlers, data);
    return () => socket.#run();
  }

  /** What the program keeps with the WebSocket. */
  get data(): D {
    return this.#data as D;
  }

  set data(value: D) {
    this.#data = value;
  }

  /** The bytes that the client has not taken. */
  get bufferedAmount(): i64 {
    return done(this.#call(BUFFERED));
  }

  /**
   * Leaves a message for the client, without waiting. After the end nobody gets it. A client that lets more bytes than
   * `maxBuffered` wait loses the WebSocket, with the code 1009.
   */
  send(data: string | Bytes | Uint8Array): void {
    const call = this.#call(SEND);
    if (typeof data === "string") {
      call.flag(true).text(data);
    } else {
      call.flag(false).bytes(partOfAny(data));
    }
    done(call);
  }

  /** Ends the WebSocket. The messages that the client had sent still come. Ending it twice does nothing. */
  close(code?: i32, reason: string = ""): void {
    checked(this.#call(CLOSE).number(code === undefined ? NONE : whole(code)).text(reason));
  }

  /** Sends a ping. The server sends one by itself to a client that says nothing for 30 seconds. */
  ping(data: Bytes = Bytes.empty()): void {
    checked(this.#call(PING).bytes(partOfAny(data)));
  }

  /** The messages until the end, for a loop in place of the handler `message`. */
  async *messages(): AsyncGenerator<string | Bytes, void, unknown> {
    this.#readers += 1;
    try {
      while (true) {
        const message = this.#handed.shift();
        if (message !== undefined) {
          this.#taken.notifyOne();
          yield message;
        } else if (this.#isOver) {
          return;
        } else {
          await this.#arrived.wait();
        }
      }
    } finally {
      this.#readers -= 1;
      this.#taken.notifyOne();
    }
  }

  /** Gets the messages that `ws.publish` sends to `topic`, until the end. */
  subscribe(topic: string): void {
    if (!this.#isOver && !this.#topics.has(topic)) {
      this.#topics.add(topic);
      join(topic, this.#take);
    }
  }

  unsubscribe(topic: string): void {
    if (this.#topics.delete(topic)) {
      leave(topic, this.#take);
    }
  }

  #call(operation: i64): Call {
    return this.#served.call(operation).number(this.#place);
  }

  /** Gives the program all that comes, until the end. */
  async #run(): Promise<void> {
    done(this.#call(OPEN));
    try {
      this.#guarded(() => this.#handlers.open?.(this));
      let came = await this.#next();
      while (came.message !== undefined) {
        await this.#give(came.message);
        came = await this.#next();
      }
      this.#end();
      const { code, reason } = came;
      this.#guarded(() => this.#handlers.close?.(this, code, reason));
    } finally {
      done(this.#call(FINISH));
    }
  }

  async #next(): Promise<Came> {
    const call = this.#call(NEXT);
    await call.start();
    const kind = call.numberAt(0);
    let message: string | Bytes | undefined;
    if (kind === TEXT) {
      message = call.textAt(0);
    } else if (kind === BYTES) {
      const length = call.numberAt(1);
      message = length === 0
        ? Bytes.empty()
        : bytesOver({ bytes: call.bytesAt(0), start: 0, length });
    }
    const isEnd = message === undefined;
    const came = {
      message,
      code: isEnd ? i32(call.numberAt(1)) : 0,
      reason: isEnd ? call.textAt(0) : "",
    };
    call.end();
    return came;
  }

  /** Gives a message to the loop that reads them, or to the handler. */
  async #give(message: string | Bytes): Promise<void> {
    if (this.#hasFailed) {
      return;
    }
    if (this.#readers > 0) {
      this.#handed.push(message);
      this.#arrived.notifyOne();
      while (this.#handed.length > 0 && this.#readers > 0) {
        await this.#taken.wait();
      }
      if (this.#handed.length === 0) {
        return;
      }
      // The loop left before it took the message.
      this.#handed.length = 0;
    }
    try {
      await this.#handlers.message?.(this, message);
    } catch (error) {
      this.#fail(error);
    }
  }

  #end(): void {
    this.#isOver = true;
    this.#arrived.notifyAll();
    for (const topic of this.#topics) {
      leave(topic, this.#take);
    }
    this.#topics.clear();
  }

  #guarded(handler: () => void): void {
    try {
      handler();
    } catch (error) {
      this.#fail(error);
    }
  }

  /** Ends the WebSocket for an error of a handler. */
  #fail(error: unknown): void {
    this.#hasFailed = true;
    // The client does not read why.
    done(this.#call(CLOSE).number(whole(FAILED)).text(""));
    const { error: handler } = this.#handlers;
    if (handler === undefined || !(error instanceof Error)) {
      report(error);
      return;
    }
    try {
      handler(this, error);
    } catch (other) {
      report(other);
    }
  }
}

/** Runs an operation that says what is wrong with its arguments. */
function checked(call: Call): void {
  call.now();
  const wrong = call.hasFailed ? call.textAt(0) : "";
  call.end();
  if (wrong !== "") {
    const error = new RangeError(wrong);
    error.code = "ERR_WS_ARGUMENT";
    throw error;
  }
}

function millisOf(time: Duration | undefined): i64 {
  return time === undefined ? NONE : i64(Math.max(Math.ceil(time.totalMillis()), 1));
}

/** The names and the values after the first of `texts`. */
function pairsOf(texts: readonly string[]): [string, string][] {
  const pairs: [string, string][] = [];
  for (let place = 1; place + 1 < texts.length; place += 2) {
    pairs.push([elementAt(texts, place), elementAt(texts, place + 1)]);
  }
  return pairs;
}

/**
 * Answers a request that asks for a WebSocket, and gives its messages to `handlers`. Any other request is an `HttpError`
 * with the status 426 or 400, and one from the page of another origin that is not in `origins`, with 403.
 * @example
 * ```ts
 * import type { Ctx } from "rt:http";
 * export function GET(ctx: Ctx): Response {
 *   return ws.upgrade(ctx, {
 *     open: (socket) => socket.subscribe("room"),
 *     message: (_socket, text) => ws.publish("room", text),
 *   });
 * }
 * ```
 */
export function upgrade<D = undefined>(
  ctx: Ctx,
  handlers: SocketHandlers<D>,
  options: UpgradeOptions<D> = {},
): Response {
  const { origins = [], compress = false } = options;
  const origin = ctx.headers.get("origin");
  const isAllowed = origins.includes(ANY) || (origin !== null && origins.includes(origin));
  if (!isAllowed && !comesFromHere(ctx)) {
    throw new HttpError(FORBIDDEN, "The WebSocket comes from another site");
  }
  const protocols = checkedProtocols(options.protocols ?? []);
  const served = ctx.served$;
  const call = served
    .call(UPGRADE)
    .number(options.maxMessage ?? MAX_MESSAGE)
    .number(options.maxBuffered ?? MAX_BUFFERED)
    .number(millisOf(options.idleTimeout))
    .flag(compress)
    .number(wholeOf(protocols.length))
    .text(ctx.method);
  for (const protocol of protocols) {
    call.text(protocol);
  }
  for (const [name, value] of ctx.headers) {
    call.text(name).text(value);
  }
  call.now();
  const [status, place, texts] = [i32(call.numberAt(0)), call.numberAt(1), call.texts()];
  call.end();
  const [first = ""] = texts;
  if (status !== SWITCHING) {
    throw new HttpError(status, first, { headers: pairsOf(texts) });
  }
  const run = ServerSocket.accepted$(served, place, first, handlers, options.data);
  const answer = Answer.switched$(pairsOf(texts), Number(place), () => served.keep(run()));
  return retyped<Answer, Response>(answer);
}
