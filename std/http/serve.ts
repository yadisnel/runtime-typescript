// The servers that a program starts in its code. The compiler gives a program that imports `serve` what answers the
// requests, as it does for the default export of `src/main.ts`, and `std/web/serve.ts` asks here for their
// applications. The operations are those of `crates/rt-std-http/src/servers.rs`.
import { Call } from "../lang/calls.ts";
import { checkedPort, errorOf } from "../net/errors.ts";
import { wrapped } from "../net/native.ts";
import type { TlsServerConfig } from "../net/tls.ts";
import type { Duration } from "../time/duration.ts";
import { done } from "../web/call_bytes.ts";
import type { Ctx } from "../web/context.ts";
import { requestModule, wholeOf } from "../web/native.ts";
import type { Application, FetchApp } from "../web/serve.ts";
import { servers } from "../web/servers.ts";

const LISTEN: i64 = 41;
const STOP: i64 = 42;
const SERVER_OF: i64 = 43;
/** What a call says of something that the program does not give: the project does, in its `rt.toml`. */
const NOT_GIVEN: i64 = -1;
/** The number of the server of `src/main.ts`, which is not here. */
const OF_MAIN: i64 = 0;
/** The places of the texts of a server that does not start. */
const MESSAGE: i64 = 0;
const CODE: i64 = 1;
/** The code of options that are wrong, which is no error of the network. */
const WRONG_OPTIONS = "ERR_SERVE_OPTIONS";
/** How a server speaks HTTP/2: not at all, when its clients choose it in TLS, and also in plain text. */
const HTTP1_ONLY: i64 = 0;
const WITH_TLS: i64 = 1;
const IN_PLAIN_TEXT: i64 = 2;

/** What one server takes, in place of `[limits]` of `rt.toml`. */
export interface ServeLimits {
  /** The most bytes of a body. */
  readonly body?: i64;
  /** The most bytes of the headers of a request. */
  readonly headers?: i64;
  /** The most headers of a request. */
  readonly headerCount?: i32;
  /** How long a client may take to send the headers. */
  readonly headerTimeout?: Duration;
  /** How long a connection may be without a request. */
  readonly idleTimeout?: Duration;
  /** How long the program may take to answer. */
  readonly requestTimeout?: Duration;
}

/** What a server does. What is not given is as `rt.toml` says. */
export interface ServeOptions {
  /** Where it listens. With 0 the system chooses a port, the same for every core, which `Server.port` has. */
  readonly port?: i32;
  /** The IP address where it listens: `0.0.0.0` for every one of IPv4 and `::` for every one of both families. */
  readonly hostname?: string;
  /** The certificate, from `tls.serverConfig` of `rt:net`. Its `alpn` does not count: `http2` says the protocols. */
  readonly tls?: TlsServerConfig;
  /**
   * Whether the clients that come with TLS may choose HTTP/2, which is `true` unless it is given. With `"h2c"` the
   * others may use it too, without asking first.
   */
  readonly http2?: boolean | "h2c";
  readonly limits?: ServeLimits;
  /** The blocks of addresses, as `10.0.0.0/8`, whose `X-Forwarded-*` and `Forwarded` say who the client is. */
  readonly trustProxy?: readonly string[];
}

/** How `Server.stop` ends. */
export interface StopOptions {
  /** How long the requests under way have to end, in place of `shutdown.drain`. The connections close after it. */
  readonly drain?: Duration;
}

/** The applications of the servers of this core, by their numbers. */
const applications = new Map<i64, Application>();

function serverCall(operation: i64): Call {
  return new Call(requestModule(), operation);
}

async function answered(app: Application, ctx: Ctx): Promise<Response> {
  const own = servers.functions?.(ctx);
  if (own !== undefined) {
    return app.around === undefined ? await own() : await app.around(ctx, own);
  }
  if (app.takesBodies$ !== true) {
    await ctx.whole$();
  }
  return await app.fetch(ctx.req, ctx);
}

servers.answer = (id, ctx): Promise<Response> | undefined => {
  const number = done(serverCall(SERVER_OF).number(wholeOf(id)));
  const app = number === OF_MAIN ? undefined : applications.get(number);
  return app === undefined ? undefined : answered(app, ctx);
};

function numberOfHttp2(http2: boolean | "h2c"): i64 {
  if (http2 === "h2c") {
    return IN_PLAIN_TEXT;
  }
  return http2 ? WITH_TLS : HTTP1_ONLY;
}

function wrong(message: string): TypeError {
  const error = new TypeError(message);
  error.code = WRONG_OPTIONS;
  return error;
}

/** A limit, which is more than zero. */
function amount(name: string, value: i64 | undefined): i64 {
  if (value === undefined) {
    return NOT_GIVEN;
  }
  if (value <= 0) {
    throw wrong(`The limit '${name}' is more than zero, and this one is ${value}`);
  }
  return value;
}

/** Adds the limits, in the order of `LIMITS` of `servers.rs`. */
function withLimits(call: Call, limits: ServeLimits): Call {
  const { headerCount } = limits;
  return call
    .number(amount("body", limits.body))
    .number(amount("headers", limits.headers))
    .number(
      amount("headerCount", headerCount === undefined ? undefined : wrapped<i32, i64>(headerCount)),
    )
    .number(amount("headerTimeout", limits.headerTimeout?.totalNanos))
    .number(amount("idleTimeout", limits.idleTimeout?.totalNanos))
    .number(amount("requestTimeout", limits.requestTimeout?.totalNanos));
}

/** The error of a server that does not start. */
function failed(call: Call): Error {
  const error = call.textAt(CODE) === WRONG_OPTIONS ? wrong(call.textAt(MESSAGE)) : errorOf(call);
  call.end();
  return error;
}

let started: (number: i64, port: i32) => Server;

/**
 * A server that `serve` started. The process goes on while it has one that is open.
 * @example
 * ```ts
 * async function answerOnce(app: FetchApp): Promise<string> {
 *   const server = serve(app, { port: 0, hostname: "127.0.0.1" });
 *   const answer = await fetch(`http://127.0.0.1:${server.port}/`);
 *   await server.stop();
 *   return await answer.text();
 * }
 * ```
 */
export class Server {
  readonly #number: i64;
  #stopped: Promise<void> | undefined = undefined;
  /** Where it listens: with the option `port: 0`, the one that the system chose. */
  readonly port: i32;

  static {
    started = (number, port) => new Server(number, port);
  }

  private constructor(number: i64, port: i32) {
    this.#number = number;
    this.port = port;
  }

  /**
   * Takes no more connections in this core and waits for the requests that are under way, for as long as `drain` or
   * `shutdown.drain` says. Each core stops its own. The calls after the first wait for the same end.
   * @example
   * ```ts
   * import { Duration } from "rt:time";
   * async function close(server: Server): Promise<void> {
   *   await server.stop({ drain: Duration.seconds(5) });
   * }
   * ```
   */
  stop(options: StopOptions = {}): Promise<void> {
    this.#stopped ??= this.#stop(options.drain);
    return this.#stopped;
  }

  async #stop(drain: Duration | undefined): Promise<void> {
    // One below zero has passed already.
    const nanos = drain?.isNegative() === true ? 0 : drain?.totalNanos ?? NOT_GIVEN;
    const call = serverCall(STOP).number(this.#number).number(nanos);
    await call.start();
    call.end();
    applications.delete(this.#number);
  }
}

/**
 * Starts a server of `app` in this core. Every core runs the same modules, so a call at the top level of one starts it
 * in all of them, and the connections go to one core or another. The servers answer once the modules of their core have
 * run, with a 503 until the hooks of `onStart` end.
 *
 * A program may have several, with or without a default export of `src/main.ts`, and each one needs a port of its own.
 * @example
 * ```ts
 * const open = router([route("/", { GET: (ctx) => ctx.text("hello") })]);
 * const inside = router([route("/stats", { GET: (ctx) => ctx.json({ cores: 4 }) })]);
 * function start(): Server[] {
 *   return [serve(open, { port: 8080 }), serve(inside, { port: 9090, hostname: "127.0.0.1" })];
 * }
 * ```
 */
export function serve(app: FetchApp, options: ServeOptions = {}): Server {
  const { port, hostname = "", tls, http2 = true, limits = {}, trustProxy } = options;
  const call = serverCall(LISTEN)
    .number(port === undefined ? NOT_GIVEN : wrapped<i32, i64>(checkedPort(port)))
    .number(tls?.number$ ?? NOT_GIVEN)
    .number(numberOfHttp2(http2));
  withLimits(call, limits).flag(trustProxy !== undefined).text(hostname);
  for (const block of trustProxy ?? []) {
    call.text(block);
  }
  call.now();
  if (call.hasFailed) {
    throw failed(call);
  }
  const number = call.numberAt(0);
  const server = started(number, wrapped<i64, i32>(call.numberAt(1)));
  call.end();
  applications.set(number, app);
  return server;
}
