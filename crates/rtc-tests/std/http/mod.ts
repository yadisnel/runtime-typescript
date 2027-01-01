// The exports of `rt:http` as its contracts declare them, for the programs of the suites that have no `std`.

import type { HashMap } from "rt:collections";
import type { Bytes } from "rt:bytes";
import type { Logger, LogLevel } from "rt:log";
import type { NatsClient } from "rt:nats";
import type { Redis } from "rt:redis";
import type { Duration, Timestamp } from "rt:time";
import type { Ctx as OwnCtx } from "../web/context.ts";
// What the forms of `rt:ui` take.
import { AnyAction, AnyQuery, ServerFunction } from "./fn/function.ts";

export { AnyAction, AnyQuery, ServerFunction };

export declare function serve(app: FetchApp, options?: ServeOptions): Server;

export interface FetchApp { fetch(req: Request, ctx: Ctx): Promise<Response> | Response }

export declare function route<T extends object | string>(pattern: T extends string ? T : string, handlers: MethodHandlers<ParamsOf<T>>): RouteDef;

export declare function router(routes: readonly RouteDef[], options?: RouterOptions): Router;

export declare function middleware<In extends object = object, Out extends object = object>(f: (ctx: Ctx<object, In, Out>, next: () => Promise<Response>) => Promise<Response> | Response): Middleware<In, Out>;

export declare function parseCookie(header: string): [string, string][];

export declare function serializeCookie(name: string, value: string, options?: CookieOptions): string;

export declare function cors(options?: { origin?: string | string[] | ((o: string) => boolean); methods?: string[]; headers?: string[]; exposeHeaders?: string[]; credentials?: boolean; maxAge?: Duration }): Middleware;

export declare function compress(options?: { encodings?: ("br" | "gzip" | "zstd")[]; minSize?: i64; level?: i32 }): Middleware;

export declare function securityHeaders(options: SecurityHeaderOptions): Middleware;

export declare function rateLimit(options: { limit: i32; window: Duration; key?: (ctx: Ctx) => string; backend?: "core" | RedisBackend }): Middleware;

export declare function bodyLimit(bytes: i64): Middleware;

export declare function decodeBody(codings: readonly ("gzip" | "br" | "zstd")[]): Middleware;

export declare function requestTimeout(d: Duration): Middleware;

export declare function serveDir(dir: string, options?: { index?: string; immutable?: boolean; listing?: boolean }): Handler;

export declare function requestLog(options?: { level?: LogLevel; skip?: (ctx: Ctx) => boolean }): Middleware;

export declare class HttpError extends Error { constructor(status: i32, message?: string, options?: { expose?: boolean; headers?: HeadersInit; cause?: unknown }); status: i32; expose: boolean; headers: Headers; }

export declare function httpClient(options?: ClientOptions): HttpClient;

export declare class HttpClientError extends Error { status: i32; url: string; body: string; code: "ERR_HTTP_STATUS" }

export interface ClientRequestInit extends RequestInit { query?: HashMap<string, string | i64 | boolean> | URLSearchParams; json?: unknown; timeout?: Duration; signal?: AbortSignal }

export declare function strictPolicy(): OutboundPolicy;

export declare function query<I, O>(f: (ctx: Ctx, input: I) => O | Promise<O>, options?: { cache?: Duration | "no-store"; invalidatedBy?: AnyAction[] }): Query<I, O>;

export declare function action<I, O>(f: (ctx: Ctx, input: I) => O | Promise<O>, options?: { invalidates?: AnyQuery[] | "page"; csrf?: boolean; bodyLimit?: i64; rateLimit?: { limit: i32; window: Duration } }): Action<I, O>;

export declare function stream<I, O>(f: (ctx: Ctx, input: I) => AsyncIterable<O>, options?: { id?: (value: O) => string }): Stream<I, O>;

export declare function task<I extends Sendable>(f: (input: I) => Promise<void>, options?: { retries?: i32; backoff?: Duration; concurrency?: i32; queue?: "core" | RedisBackend | NatsBackend; name?: string }): Task<I>;

export declare function redirect(url: string, status?: 303 | 307 | 308, options?: { hosts?: readonly string[] }): never;

export declare function invalidate(ctx: Ctx, ...queries: AnyQuery[]): void;

export declare class FnError extends HttpError { constructor(status: i32, code: string, message?: string, options?: HttpErrorOptions & { fields?: HashMap<string, string[]> }); code: string; fields: HashMap<string, string[]> | undefined; }

export declare function csrfToken(ctx: Ctx): string;

export declare function schedule(name: string, cron: string, f: (ctx: JobContext) => Promise<void>, options?: { timezone?: string; overlap?: "skip" | "queue" | "allow"; timeout?: Duration; retries?: i32 }): void;

export interface JobContext { scheduledAt: Timestamp; attempt: i32; signal: AbortSignal; log: Logger }

export declare function onStart(f: (core: CoreId) => void | Promise<void>): void;

export declare function onStop(f: (core: CoreId) => void | Promise<void>): void;

export declare function onReload(f: () => void | Promise<void>): void;

export declare function onRequestError(f: (error: Error, request: { method: string; path: string; route: string; traceId: string }, ctx: { kind: "page" | "endpoint" | "function" | "middleware" | "island"; island?: string }) => void | Promise<void>): void;

export declare class Server {
  readonly port: i32;
  stop(options?: StopOptions): Promise<void>;
}

export declare class Ctx<P extends object = object, S extends object = object, A extends object = object> {
  private constructor();
  static of<P extends object>(req: Request, params: P): Ctx<P>;
  readonly req: Request;
  readonly url: URL;
  readonly method: string;
  readonly params: P;
  query<Q>(): Q;
  body<B>(): Promise<B>;
  readonly headers: Headers;
  readonly cookies: Cookies;
  readonly ip: string;
  readonly traceId: string;
  readonly cspNonce: string;
  readonly signal: AbortSignal;
  set<K extends keyof A & string>(key: K, value: A[K]): void;
  get<K extends keyof S>(key: K): S[K];
  readonly state: S;
  json<T>(value: T, init?: ResponseInit): Response;
  text(body: string, init?: ResponseInit): Response;
  html(body: string, init?: ResponseInit): Response;
  redirect(
    url: string | URL,
    status?: 301 | 302 | 303 | 307 | 308,
    options?: { readonly hosts?: readonly string[] },
  ): Response;
  notFound(): Response;
  status(code: i32, body?: string): Response;
  stream(source: ReadableStream<Uint8Array> | AsyncIterable<string | Bytes>, init?: ResponseInit): Response;
  file(path: string, options?: { contentType?: string; download?: string }): Promise<Response>;
  header(name: string, value: string): void;
  answered(response: Response): Headers;
  waitUntil(p: Promise<unknown>): void;
}

export declare class Cookies {
  private constructor();
  static of(request: Headers, answer: Headers): Cookies;
  get(name: string): string | undefined;
  getAll(): [string, string][];
  set(name: string, value: string, options?: CookieOptions): void;
  delete(name: string, options?: Pick<CookieOptions, "domain" | "partitioned" | "path" | "sameSite">): void;
}

export declare class HttpClient {
  private constructor();
  request(method: string, url: string | URL, init?: ClientRequestInit): Promise<Response>;
  get(url: string | URL, init?: ClientRequestInit): Promise<Response>;
  post(url: string | URL, init?: ClientRequestInit): Promise<Response>;
  put(url: string | URL, init?: ClientRequestInit): Promise<Response>;
  patch(url: string | URL, init?: ClientRequestInit): Promise<Response>;
  delete(url: string | URL, init?: ClientRequestInit): Promise<Response>;
  head(url: string | URL, init?: ClientRequestInit): Promise<Response>;
  getJson<T>(url: string | URL, init?: ClientRequestInit): Promise<T>;
  postJson<B, T>(url: string | URL, body: B, init?: ClientRequestInit): Promise<T>;
  stats(): { open: i32; idle: i32; requests: i64; reused: i64 };
  close(): Promise<void>;
}

export declare class CookieJar {
  constructor();
  get(url: string | URL): Cookie[];
  set(url: string | URL, setCookie: string): void;
  clear(): void;
  toJSON(): CookieJarData;
  static fromJSON(data: CookieJarData): CookieJar;
}

export declare class Task<I> {
  enqueue(input: I, options?: { delay?: Duration; key?: string }): Promise<void>;
}

export declare class Query<I, O> extends AnyQuery {
  readonly kind: "query";
  get url(): string;
  answer$(ctx: OwnCtx): Promise<Response>;
  // The request of a page of `rt:ui`.
  call(ctx: OwnCtx, input: I): Promise<O>;
  call(ctx: Ctx, input: I): Promise<O>;
}

export declare class Action<I, O> extends AnyAction {
  readonly kind: "action";
  answer$(ctx: OwnCtx): Promise<Response>;
  call(ctx: Ctx, input: I): Promise<O>;
}

export declare class Stream<I, O> extends ServerFunction {
  readonly kind: "stream";
  answer$(ctx: OwnCtx): Promise<Response>;
  readonly takes?: I;
  readonly gives?: O;
}

export declare class FormAction<I, O> extends AnyAction {
  readonly kind: "action";
  answer$(ctx: OwnCtx): Promise<Response>;
  call(ctx: Ctx, input: I | FormData): Promise<ActionResult<O>>;
  resultOf(ctx: Ctx): ActionResult<O> | undefined;
}

export declare function formAction<I, O>(f: (ctx: Ctx, input: I) => Promise<O>, options?: FormActionOptions): FormAction<I, O>; interface FormActionOptions { invalidates?: AnyQuery[] | "page"; secrets?: string[] }

export interface HttpErrorOptions { expose?: boolean; headers?: HeadersInit; cause?: unknown }

export type ActionResult<O> = { ok: true; value: O } | { ok: false; fieldErrors: HashMap<string, string[]>; formError?: string | undefined; values: HashMap<string, string> };

// What the contracts name and do not declare.

export interface ServeOptions { port?: i32; hostname?: string; http2?: boolean | "h2c"; trustProxy?: string[] }
export type Handler<P extends object = object, S extends object = object> = (ctx: Ctx<P, S>) => Response | Promise<Response>;
export type ErrorHandler = (error: Error, ctx: Ctx) => Response | Promise<Response>;
export interface MethodHandlers<P extends object> { GET?: Handler<P>; POST?: Handler<P>; PUT?: Handler<P>; PATCH?: Handler<P>; DELETE?: Handler<P> }
type ParamsOf<T extends object | string> = T extends object ? T : object;
export interface RouteDef { readonly pattern: string }
export interface RouterOptions { middleware?: Middleware[]; notFound?: Handler; onError?: ErrorHandler }
export interface StopOptions { drain?: Duration }
export interface Router extends FetchApp { readonly around?: Handler }
export interface Middleware<In extends object = object, Out extends object = object> { readonly step: (ctx: Ctx<object, In, Out>, next: () => Promise<Response>) => Promise<Response> | Response; readonly adds: readonly string[] }
export interface Cookie { readonly name: string; readonly value: string; readonly domain: string; readonly hostOnly: boolean; readonly path: string; readonly secure: boolean; readonly httpOnly: boolean; readonly expires?: number }
export interface CookieJarData { readonly cookies: readonly Cookie[] }
export interface CookieOptions { domain?: string; path?: string; expires?: Date; maxAge?: Duration; secure?: boolean; httpOnly?: boolean; sameSite?: "strict" | "lax" | "none"; partitioned?: boolean; }
export interface SecurityHeaderOptions { csp?: string | false; hsts?: Duration | false; frame?: "deny" | "sameorigin" | false; referrerPolicy?: string | false; openerPolicy?: string | false; }
export interface ClientOptions { baseUrl?: string; headers?: HeadersInit; timeout?: Duration; connectTimeout?: Duration; retry?: RetryOptions; allowPrivate?: boolean }
export interface OutboundPolicy { readonly allowPrivate: boolean; readonly allow: readonly string[]; readonly deny: readonly string[]; readonly strict: boolean }
export type RedisBackend = Redis;
export type NatsBackend = NatsClient;
type Sendable = unknown;
type CoreId = i32;
