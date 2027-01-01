// `Ctx`: a request with what its route, its middleware and its answer add to it.
import { retyped } from "../lang/native.ts";
import { leadsTo } from "./base_path.ts";
import { used } from "./body.ts";
import type { ContentEncoding } from "./coding.ts";
import { Cookies } from "./cookies.ts";
import type { FormData as Form } from "./formdata.ts";
import { HttpError } from "./http_error.ts";
import type { HandlerKind } from "./insights.ts";
import { noRequest, type PageHoles } from "./no_request.ts";
import { InputError } from "./problem.ts";
import { ReadableStream as Stream } from "./readable.ts";
import { Request as Asked } from "./request.ts";
import { Response as Answer } from "./response.ts";
import { Served } from "./served.ts";
import { madeOfTexts, madeOfValues, ValidationError } from "./texts.ts";
import { validate } from "./validated.ts";

const TYPE = "content-type";
const TEXT_TYPE = "text/plain; charset=utf-8";
const JSON_TYPE = "application/json";
const HTML_TYPE = "text/html; charset=utf-8";
const FOUND = 302;
const BAD_REQUEST = 400;
const NOT_FOUND = 404;
const UNSUPPORTED = 415;
const MULTIPART_TYPE = "multipart/form-data";
const FORM_TYPE = "application/x-www-form-urlencoded";
/** The headers that speak of one answer. */
const CACHE_CONTROL = "cache-control";
const OF_AN_ANSWER = [TYPE, CACHE_CONTROL, "etag", "last-modified"];
/** What `ui/client/sw.ts` asks with for the pages that it keeps. */
const PRECACHE = "rt-precache";
const PRIVATE = "private, no-cache";

/** What the caches may do with an answer that has a cookie, when without it they do what `usual` says. */
function privately(usual: string): string {
  return /\b(?:private|no-store)\b/.test(usual) ? usual : PRIVATE;
}
const REDIRECTS = [301, FOUND, 303, 307, 308];
const SCHEMES = ["http:", "https:"];

export interface RedirectOptions {
  /** The other hosts where the answer may lead, such as `accounts.example.com`. */
  readonly hosts?: readonly string[];
}

/** How the browser takes a file that a route answers with. */
export interface FileOptions {
  /** The type of the file, in place of the one of its extension. */
  readonly contentType?: string;
  /** The name with which the browser saves the file instead of showing it. */
  readonly download?: string;
}

/** Some bytes of `rt:bytes`. */
interface Bytes {
  toUint8Array(): Uint8Array;
}

/** The header that makes a browser save a file with the name `name` (RFC 6266). */
function attachment(name: string): string {
  // `encodeURIComponent` leaves these, which a name in a header may not have.
  const rest = (char: string): string => `%${char.charCodeAt(0).toString(16).toUpperCase()}`;
  const encoded = encodeURIComponent(name.toWellFormed()).replace(/['()*]/g, rest);
  return `attachment; filename*=UTF-8''${encoded}`;
}

/** The bytes of each value of `source`, with the texts in UTF-8. */
async function* encoded(source: AsyncIterable<string | Bytes | Uint8Array>): AsyncGenerator<
  Uint8Array
> {
  const encoder = new TextEncoder();
  for await (const value of source) {
    if (typeof value === "string") {
      yield encoder.encode(value);
    } else {
      yield value instanceof Uint8Array ? value : value.toUint8Array();
    }
  }
}

/** The error of an answer that would lead to a place that the program has not allowed. */
function astray({ protocol, hostname }: URL): TypeError {
  const place = SCHEMES.includes(protocol) ? `the host '${hostname}'` : `a URL with '${protocol}'`;
  const error = new TypeError(`A redirect to ${place} needs its host in 'hosts'`);
  error.code = "ERR_REDIRECT_HOST";
  return error;
}

/** `init` with the type `type`, unless it has another. */
function typed(init: ResponseInit, type: string): ResponseInit {
  const headers = new Headers(init.headers);
  if (!headers.has(TYPE)) {
    headers.set(TYPE, type);
  }
  return { ...init, headers };
}

/** What `make` gives. A value that is not of its type is an error of the client. */
function made<T>(make: () => T): T {
  try {
    return make();
  } catch (error) {
    if (error instanceof ValidationError) {
      throw new InputError(error);
    }
    throw error;
  }
}

/** The fields of `form` that are not files, which the program has in `formData`. */
function textsOf(form: FormData): [string, string][] {
  const fields: [string, string][] = [];
  for (const [name, value] of form) {
    if (typeof value === "string") {
      fields.push([name, value]);
    }
  }
  return fields;
}

/** The value of the fields of a query or of a form. */
function madeOfFields<T>(fields: Iterable<[string, string]>): T {
  const pairs = [...fields];
  const names = pairs.map(([name]) => name);
  const values = pairs.map(([, value]) => value);
  return made(() => madeOfTexts<T>(names, values));
}

function parsed(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch (error) {
    const options = error instanceof Error ? { cause: error } : {};
    throw new HttpError(BAD_REQUEST, "The body is not JSON", options);
  }
}

/** The type of a body without its parameters: `application/json` of `application/json; charset=utf-8`. */
function kindOf(type: string): string {
  const [kind = ""] = type.split(";");
  return kind.trim().toLowerCase();
}

/** The name in a query of the parts of the page that the browser has. */
const SEGMENTS = "_rt_segments=";

/** The address of a request as the program sees it, and the parts of the page that the client router said in it. */
interface Address {
  readonly url: URL;
  readonly segments: readonly string[];
}

function addressOf(url: string): Address {
  const start = url.indexOf("?");
  if (start < 0 || !url.includes(SEGMENTS, start)) {
    return { url: new URL(url), segments: [] };
  }
  const fields = url.slice(start + 1).split("&");
  const own = fields.find((field) => field.startsWith(SEGMENTS)) ?? SEGMENTS;
  const others = fields.filter((field) => !field.startsWith(SEGMENTS)).join("&");
  const path = url.slice(0, start);
  return {
    url: new URL(others === "" ? path : `${path}?${others}`),
    segments: listOf(own.slice(SEGMENTS.length)),
  };
}

/** The list that `text`, a value of a query, has; empty when it encodes nothing. */
function listOf(text: string): readonly string[] {
  try {
    return decodeURIComponent(text).split(",");
  } catch {
    return [];
  }
}

/** What is of a request and not of one of its contexts. */
class Shared {
  /** The headers that go with the answer besides its own. */
  readonly added = new Headers();
  /** The headers of the answer when it has no others with their names. */
  readonly defaults = new Headers();
  /** The request in the server. */
  readonly served: Served;
  /** The names of the state, and the value of each one in the same place. */
  readonly names: string[] = [];
  readonly values: unknown[] = [];
  /** The address of the client. */
  readonly ip: string;
  /** The nonce of a page that is made for no request. */
  readonly mark: string | undefined;
  /** The segments that the `[...name]` of its route took. */
  rest: readonly string[] | undefined;
  address: Address | undefined;
  holes: PageHoles | null = null;
  cookies: Cookies | undefined;
  /** The pattern of its route, with the text of each of its parameters, and what runs now. */
  pattern = "";
  texts: readonly string[] = [];
  kind: HandlerKind = "endpoint";
  /** What a form left for the code of the islands of the page. */
  left = "";

  constructor(ip: string, served: Served, mark?: string) {
    this.ip = ip;
    this.served = served;
    this.mark = mark;
  }
}

/**
 * The context of a request for one of its steps: `P` has the parameters of its route, `S` what the steps before have set,
 * and `A` what this one may set.
 * @example
 * ```ts
 * import { type Ctx } from "rt:http";
 * export async function POST(ctx: Ctx): Promise<Response> {
 *   const { name } = await ctx.body<{ name: string }>();
 *   return ctx.json({ name }, { status: 201 });
 * }
 * ```
 */
export class Ctx<P extends object = object, S extends object = object, A extends object = object> {
  readonly #req: Request;
  readonly params: P;
  readonly #shared: Shared;

  private constructor(req: Request, params: P, shared: Shared) {
    this.#req = req;
    this.params = params;
    this.#shared = shared;
  }

  static of<P extends object>(req: Request, params: P): Ctx<P> {
    return new Ctx(req, params, new Shared("", new Served(0)));
  }

  /** The context of a request that the server has received from the address `ip`. */
  static received$(req: Request, ip: string, served: Served): Ctx {
    return new Ctx(req, {}, new Shared(ip, served));
  }

  /** The context of a page at `url` that is made for no request: what it reads of one is an error. */
  static still$(url: string, mark: string, holes: PageHoles | null): Ctx {
    const ctx = new Ctx(new Request(url), {}, new Shared("", new Served(0), mark));
    ctx.holes$ = holes;
    return ctx;
  }

  /** The holes of its page, for one with a shell. */
  get holes$(): PageHoles | null {
    return this.#shared.holes;
  }

  set holes$(holes: PageHoles | null) {
    this.#shared.holes = holes;
  }

  /** Whether it is of no request. */
  get isStill$(): boolean {
    return this.#shared.mark !== undefined;
  }

  /** An error for a page that every client gets when it reads `name`, which is of one request. */
  #needsRequest(name: string): void {
    if (this.isStill$) {
      throw noRequest(`ctx.${name}`);
    }
  }

  get req(): Request {
    this.#needsRequest("req");
    return this.#req;
  }

  /** The context of the same request with the parameters of its route, which the router reads. */
  with$<Q extends object>(params: Q): Ctx<Q, S> {
    return new Ctx<Q, S>(this.#req, params, this.#shared);
  }

  get rest$(): readonly string[] | undefined {
    return this.#shared.rest;
  }

  set rest$(segments: readonly string[] | undefined) {
    this.#shared.rest = segments;
  }

  get left$(): string {
    return this.#shared.left;
  }

  set left$(result: string) {
    this.#shared.left = result;
  }

  /** The context of the same request for the step after this one, or for a middleware that sets `B`. */
  step$<T extends object, B extends object>(): Ctx<P, T, B> {
    return new Ctx<P, T, B>(this.#req, this.params, this.#shared);
  }

  /** Whether a step has set `key`. */
  isSet$(key: string): boolean {
    const { names, values } = this.#shared;
    return names.some((name, place) => name === key && values.at(place) !== undefined);
  }

  get state(): S {
    this.#needsRequest("state");
    return madeOfValues<S>(this.#shared.names, this.#shared.values);
  }

  get<K extends keyof S>(key: K): S[K] {
    return this.state[key];
  }

  set<K extends keyof A & string>(key: K, value: A[K]): void {
    const { names, values } = this.#shared;
    const place = names.indexOf(key);
    if (place === -1) {
      names.push(key);
      values.push(value);
    } else {
      values[place] = value;
    }
  }

  get url(): URL {
    return this.#address().url;
  }

  /** The parts of the page that the browser has, which the client router says in the address. */
  get segments$(): readonly string[] {
    return this.#address().segments;
  }

  #address(): Address {
    this.#shared.address ??= addressOf(this.#req.url);
    return this.#shared.address;
  }

  get method(): string {
    return this.#req.method;
  }

  get headers(): Headers {
    this.#needsRequest("headers");
    return this.#req.headers;
  }

  /** The query as a `Q`. One that is not, the client reads why with a 400. */
  query<Q>(): Q {
    this.#needsRequest("query");
    return madeOfFields<Q>(this.url.searchParams);
  }

  /** The body, in JSON or a form, as a `B`. One that is not, the client reads why with a 400. */
  async body<B>(): Promise<B> {
    this.#needsRequest("body");
    const kind = kindOf(this.headers.get(TYPE) ?? "");
    if (kind === FORM_TYPE) {
      return madeOfFields<B>(new URLSearchParams(await this.req.text()));
    }
    if (kind === MULTIPART_TYPE) {
      return madeOfFields<B>(textsOf(await this.form$()));
    }
    if (kind !== JSON_TYPE && !kind.endsWith("+json")) {
      throw new HttpError(UNSUPPORTED, `The body is JSON or a form, and not '${kind}'`);
    }
    const value = parsed(await this.req.text());
    return made(() => validate<B>(value));
  }

  get ip(): string {
    this.#needsRequest("ip");
    return this.#shared.ip;
  }

  /**
   * The nonce that the policy of the answer has for its scripts and its styles. A page that uses it is of this request alone:
   * nothing may keep it for another.
   */
  get cspNonce(): string {
    return this.#shared.mark ?? this.#shared.served.nonce();
  }

  /**
   * The id of the trace that the request belongs to: the one of its `traceparent`, or a new one. It is empty in a context
   * of `Ctx.of`.
   */
  get traceId(): string {
    return this.#shared.served.trace();
  }

  /**
   * Aborted when the client leaves before its answer, with an `AbortError`, and when the program is late, with a
   * `TimeoutError`.
   */
  get signal(): AbortSignal {
    return this.#shared.served.signal();
  }

  /**
   * Keeps the request alive until `p` ends, after its answer has gone, inside its time limit. An error of `p` goes to the
   * log.
   */
  waitUntil(p: Promise<unknown>): void {
    this.#shared.served.keep(p);
  }

  /** The request in the server. */
  get served$(): Served {
    return this.#shared.served;
  }

  /** Calls `f` when the server begins to end, if the request is still there. */
  onDrain$(f: () => void): void {
    this.#shared.served.onDrain(f);
  }

  /** Gives the line of the request in the log the level with a number; one below zero leaves it without a line. */
  log$(level: number): void {
    this.#shared.served.log(level);
  }

  /** The pattern of the route of the request, which goes to the log too. */
  get pattern$(): string {
    return this.#shared.pattern;
  }

  /** The texts that the parameters of the pattern have. */
  get texts$(): readonly string[] {
    return this.#shared.texts;
  }

  route$(pattern: string, texts: readonly string[]): void {
    this.#shared.pattern = pattern;
    this.#shared.texts = texts;
    this.#shared.served.route(pattern);
  }

  /** What runs now for the request, for whoever is told of its error. */
  get kind$(): HandlerKind {
    return this.#shared.kind;
  }

  set kind$(kind: HandlerKind) {
    this.#shared.kind = kind;
  }

  /** Tells the log, and who observes them, of an error that has its own page. */
  failed$(error: Error): void {
    const { kind } = this.#shared;
    this.#shared.kind = "page";
    this.#shared.served.fail(error);
    this.#shared.kind = kind;
  }

  /** Gives the request so many milliseconds from when it came. */
  limit$(millis: i64): void {
    this.#shared.served.limit(millis);
  }

  /** Lets the body of the request have so many bytes, in place of `limits.body`. */
  limitBody$(bytes: i64): void {
    this.#shared.served.body.limit(bytes);
  }

  /** Lets the body of the request have one of `codings`. */
  decodeBody$(codings: readonly ContentEncoding[]): void {
    this.#shared.served.body.decode(codings);
  }

  /** The form of the body, which the program can still read once with `formData`. */
  async form$(): Promise<FormData> {
    return retyped<Form, FormData>(await retyped<Request, Asked>(this.req).formAhead$());
  }

  /** Gives the request its whole body before its handler. Nothing when it is here; an error when it is too long. */
  whole$(): Promise<void> | undefined {
    return this.#shared.served.body.whole(this.req);
  }

  /** How many cores answer the requests of the program. */
  cores$(): number {
    return this.#shared.served.cores();
  }

  get cookies(): Cookies {
    this.#needsRequest("cookies");
    this.#shared.cookies ??= Cookies.of(this.#req.headers, this.#shared.added);
    return this.#shared.cookies;
  }

  json<T>(value: T, init: ResponseInit = {}): Response {
    const text: string | undefined = JSON.stringify(value);
    if (text === undefined) {
      throw new TypeError("The value has no form in JSON");
    }
    return new Response(text, typed(init, JSON_TYPE));
  }

  text(body: string, init: ResponseInit = {}): Response {
    return new Response(body, typed(init, TEXT_TYPE));
  }

  /** `body` goes as it is: what comes from outside must be escaped before. */
  html(body: string, init: ResponseInit = {}): Response {
    return new Response(body, typed(init, HTML_TYPE));
  }

  /**
   * Sends the client to `url`, which may be relative to the URL of the request, if it is of the same host or of one of
   * `hosts`. Any other place is an error, for the address may come from the request. A text without a host goes under the
   * `base_path` of `rt.toml`.
   */
  redirect(
    url: string | URL,
    status: 301 | 302 | 303 | 307 | 308 = FOUND,
    { hosts = [] }: RedirectOptions = {},
  ): Response {
    if (!REDIRECTS.includes(status)) {
      throw new RangeError(`The status ${status} is not one of a redirect`);
    }
    // Written as a URL, a text of the program has no character that a header does not take.
    const to = leadsTo(url, this.url);
    const isKnown = to.hostname === this.url.hostname || hosts.includes(to.hostname);
    if (!isKnown || !SCHEMES.includes(to.protocol)) {
      throw astray(to);
    }
    return new Response(null, { status, headers: [["location", to.href]] });
  }

  /** An answer whose body goes as `source` gives it. A slow client makes `source` wait. */
  stream(
    source: ReadableStream<Uint8Array> | AsyncIterable<string | Bytes>,
    init: ResponseInit = {},
  ): Response {
    const given: unknown = source;
    if (given instanceof Stream && (given.isDisturbed$ || given.locked)) {
      throw used();
    }
    // A stream does not say whether its chunks are texts.
    return new Response(ReadableStream.from(encoded(source)), init);
  }

  /**
   * An answer with the file at `path`, which does not pass through the program. A file that does not open is an `FsError`.
   * `path` is not checked: for one that comes from the request there is `serveDir`.
   */
  async file(path: string, { contentType, download }: FileOptions = {}): Promise<Response> {
    const file = await this.#shared.served.file(path);
    const headers = new Headers([
      [TYPE, contentType ?? file.type],
      ["etag", file.tag],
      ["last-modified", file.modified],
    ]);
    if (download !== undefined) {
      headers.set("content-disposition", attachment(download));
    }
    const response = new Response(null, { headers });
    retyped<Response, Answer>(response).body$ = file.body;
    return response;
  }

  notFound(): Response {
    return this.status(NOT_FOUND, "Not Found");
  }

  status(code: number, body?: string): Response {
    return body === undefined
      ? new Response(null, { status: code })
      : this.text(body, { status: code });
  }

  header(name: string, value: string): void {
    if (name.toLowerCase() === TYPE) {
      this.#shared.added.set(name, value);
    } else {
      this.#shared.added.append(name, value);
    }
  }

  /** Gives the answer the header `name`, unless a handler writes it. The last call for a name counts. */
  default$(name: string, value: string): void {
    this.#shared.defaults.set(name, value);
  }

  /**
   * The headers of `response` with those of `header` and the cookies. `response` stays as it is: a program may
   * answer many requests with the same one.
   */
  answered(response: Response): Headers {
    return this.#joined(response.headers, []);
  }

  /** The headers `own` of an error with those of `header` and the cookies, except the ones of the answer that there is not. */
  refused(own: Headers): Headers {
    return this.#joined(own, OF_AN_ANSWER);
  }

  #joined(own: Headers, skipped: readonly string[]): Headers {
    const headers = new Headers(own);
    for (const [name, value] of this.#shared.added) {
      if (name === TYPE && !skipped.includes(name)) {
        headers.set(name, value);
      } else if (!skipped.includes(name)) {
        headers.append(name, value);
      }
    }
    // A cookie is of one person. The service worker, which never sees one, asks for the pages that everybody gets.
    const isOfOne = headers.has("set-cookie");
    if (isOfOne && this.#req.headers.has(PRECACHE)) {
      headers.set(CACHE_CONTROL, PRIVATE);
    }
    for (const [name, value] of this.#shared.defaults) {
      if (!headers.has(name)) {
        headers.set(name, isOfOne && name === CACHE_CONTROL ? privately(value) : value);
      }
    }
    return headers;
  }
}
