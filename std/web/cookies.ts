// The cookies of a request and of an answer (RFC 6265).

const ERROR_CODE = "ERR_COOKIE";
const HOST_PREFIX = "__host-";
const SECURE_PREFIX = "__secure-";
const ROOT = "/";
/** What a name has besides letters and digits (RFC 9110, section 5.6.2). */
const SIGNS_OF_A_NAME = "!#$%&'*+-.^_`|~";
/** What a value does not have, of the visible characters; `%` is the sign of the ones that are encoded. */
const NOT_OF_A_VALUE = '"%,;\\';
const FIRST_VISIBLE = 0x21;
const LAST_VISIBLE = 0x7e;
const SPACE = 0x20;

/** Whether a cookie goes with the requests that come from other sites. */
export type SameSite = "strict" | "lax" | "none";

/** What the cookies read of a `Duration`: an application that has none does not have its module. */
interface Lasting {
  totalSeconds(): number;
}

/** Where a cookie goes, and how long it lasts. */
export interface CookieOptions {
  domain?: string;
  /** `/` by default. */
  path?: string;
  expires?: Date;
  /**
   * The `Duration` that the browser keeps it, in whole seconds. It counts before `expires`, and zero deletes the cookie.
   */
  maxAge?: Lasting;
  /** Whether it only goes in HTTPS, which is so by default. */
  secure?: boolean;
  /** Whether the scripts of the page cannot read it, which is so by default. */
  httpOnly?: boolean;
  /** `lax` by default. */
  sameSite?: SameSite;
  partitioned?: boolean;
}

function refused(message: string): TypeError {
  const error = new TypeError(message);
  error.code = ERROR_CODE;
  return error;
}

function isVisible(text: string, at: i32): boolean {
  const code = text.charCodeAt(at);
  return code >= FIRST_VISIBLE && code <= LAST_VISIBLE;
}

function isLetterOrDigit(sign: string): boolean {
  return (sign >= "a" && sign <= "z") ||
    (sign >= "A" && sign <= "Z") ||
    (sign >= "0" && sign <= "9");
}

function isName(text: string): boolean {
  for (let at: i32 = 0; at < text.length; at += 1) {
    const sign = text.charAt(at);
    if (!isLetterOrDigit(sign) && !SIGNS_OF_A_NAME.includes(sign)) {
      return false;
    }
  }
  return text !== "";
}

function isPlain(text: string): boolean {
  for (let at: i32 = 0; at < text.length; at += 1) {
    if (!isVisible(text, at) || NOT_OF_A_VALUE.includes(text.charAt(at))) {
      return false;
    }
  }
  return true;
}

/** `text` as the value of an attribute: a `;` would start another one. */
function attribute(name: string, text: string): string {
  for (let at: i32 = 0; at < text.length; at += 1) {
    if (!(isVisible(text, at) || text.charCodeAt(at) === SPACE) || text.charAt(at) === ";") {
      throw refused(`The ${name} of a cookie cannot be ${JSON.stringify(text)}`);
    }
  }
  return `; ${name}=${text}`;
}

/** What a browser asks of a cookie to keep it. */
function check(name: string, path: string, options: CookieOptions): void {
  const isSecure = options.secure ?? true;
  const prefix = name.toLowerCase();
  if (!isSecure && (options.sameSite === "none" || options.partitioned === true)) {
    throw refused(`The cookie ${name} goes to other sites, so it has to be secure`);
  }
  if (prefix.startsWith(SECURE_PREFIX) && !isSecure) {
    throw refused(`The cookie ${name} has to be secure, as its name says`);
  }
  if (
    prefix.startsWith(HOST_PREFIX) && !(isSecure && path === ROOT && options.domain === undefined)
  ) {
    throw refused(
      `The cookie ${name} has to be secure, of the path / and without a domain, as its name says`,
    );
  }
}

function sameSiteOf(sameSite: SameSite): string {
  switch (sameSite) {
    case "strict":
      return "; SameSite=Strict";
    case "lax":
      return "; SameSite=Lax";
    case "none":
      return "; SameSite=None";
  }
}

/**
 * The value of a `Set-Cookie`. The characters that no cookie has go encoded, and `parseCookie` reads them back.
 * @example
 * ```ts
 * import { serializeCookie } from "rt:http";
 * console.log(serializeCookie("theme", "dark", { path: "/", httpOnly: true }).startsWith("theme=dark")); // true
 * ```
 */
export function serializeCookie(name: string, value: string, options: CookieOptions = {}): string {
  if (!isName(name)) {
    throw refused(`A cookie cannot have the name ${JSON.stringify(name)}`);
  }
  const path = options.path ?? ROOT;
  check(name, path, options);
  let out = `${name}=${isPlain(value) ? value : encodeURIComponent(value)}`;
  if (options.domain !== undefined) {
    out += attribute("Domain", options.domain);
  }
  out += attribute("Path", path);
  if (options.expires !== undefined) {
    if (Number.isNaN(options.expires.getTime())) {
      throw refused(`The cookie ${name} expires at an invalid date`);
    }
    out += `; Expires=${options.expires.toUTCString()}`;
  }
  if (options.maxAge !== undefined) {
    out += `; Max-Age=${Math.trunc(options.maxAge.totalSeconds())}`;
  }
  if (options.httpOnly ?? true) {
    out += "; HttpOnly";
  }
  if (options.secure ?? true) {
    out += "; Secure";
  }
  out += sameSiteOf(options.sameSite ?? "lax");
  return options.partitioned === true ? `${out}; Partitioned` : out;
}

function decoded(value: string): string {
  if (!value.includes("%")) {
    return value;
  }
  try {
    return decodeURIComponent(value);
  } catch {
    // Another program wrote it, with a `%` that encodes nothing.
    return value;
  }
}

/**
 * The names and the values of a `Cookie`, in order. What has no `=` or no name is no cookie.
 * @example
 * ```ts
 * import { parseCookie } from "rt:http";
 * const cookies = parseCookie("theme=dark; page=2");
 * console.log(cookies.length); // 2
 * ```
 */
export function parseCookie(header: string): [string, string][] {
  const found: [string, string][] = [];
  for (const pair of header.split(";")) {
    const equals = pair.indexOf("=");
    const name = equals < 0 ? "" : pair.slice(0, equals).trim();
    if (name !== "") {
      const value = pair.slice(equals + 1).trim();
      const isQuoted = value.length > 1 && value.startsWith('"') && value.endsWith('"');
      found.push([name, decoded(isQuoted ? value.slice(1, -1) : value)]);
    }
  }
  return found;
}

/** What a browser tells a cookie by, and where it takes it. */
type CookiePlace = Pick<CookieOptions, "domain" | "partitioned" | "path" | "sameSite">;

/**
 * The line that deletes a cookie. It is `Secure` only when it has to be: over HTTP a browser takes no cookie with that
 * word, and over HTTPS one without it also takes the place of a secure one.
 */
function deletion(name: string, place: CookiePlace): string {
  const prefix = name.toLowerCase();
  const secure =
    prefix.startsWith(HOST_PREFIX) ||
    prefix.startsWith(SECURE_PREFIX) ||
    place.sameSite === "none" ||
    place.partitioned === true;
  return serializeCookie(name, "", { ...place, secure, expires: new Date(0) });
}

/** Which cookie of the browser one is: it has another for each path and each domain, and keeps the partitioned apart. */
interface Written {
  readonly name: string;
  readonly path: string;
  readonly domain: string | undefined;
  readonly partitioned: boolean;
  readonly line: string;
}

/**
 * The cookies of a request, and those of its answer. What is set or deleted is read at once.
 * @example
 * ```ts
 * import type { Ctx } from "rt:http";
 * export function POST(ctx: Ctx): Response {
 *   ctx.cookies.set("theme", "dark");
 *   return ctx.text(ctx.cookies.get("theme") ?? "");
 * }
 * ```
 */
export class Cookies {
  private pairs: [string, string][];
  private readonly answer: Headers;
  private written: Written[] = [];

  private constructor(pairs: [string, string][], answer: Headers) {
    this.pairs = pairs;
    this.answer = answer;
  }

  /** The cookies of a request with the headers `request`, whose answer has the headers `answer`. */
  static of(request: Headers, answer: Headers): Cookies {
    return new Cookies(parseCookie(request.get("cookie") ?? ""), answer);
  }

  /** The value of the first one with the name: a browser sends the one of the longest path first. */
  get(name: string): string | undefined {
    return this.pairs.find((pair) => pair[0] === name)?.[1];
  }

  getAll(): [string, string][] {
    return this.pairs.map(([name, value]) => [name, value]);
  }

  set(name: string, value: string, options: CookieOptions = {}): void {
    this.write(name, serializeCookie(name, value, options), options);
    this.pairs = [...this.pairs.filter((pair) => pair[0] !== name), [name, value]];
  }

  /** The browser deletes the one of the path `/`, which this request still reads. */
  forget$(name: string): void {
    this.write(name, deletion(name, {}), {});
  }

  /**
   * The browser deletes the one that has the same path and domain it was set with, and is `partitioned` if that one was. In
   * a page inside of another site it needs the `sameSite: "none"` that it was set with.
   */
  delete(name: string, options: CookiePlace = {}): void {
    this.write(name, deletion(name, options), options);
    this.pairs = this.pairs.filter((pair) => pair[0] !== name);
  }

  /** Puts `line` in the answer, in the place of the one it had for the same cookie. */
  private write(name: string, line: string, options: CookiePlace): void {
    const path = options.path ?? ROOT;
    const partitioned = options.partitioned ?? false;
    const isSame = (one: Written): boolean =>
      one.name === name &&
      one.path === path &&
      one.domain === options.domain &&
      one.partitioned === partitioned;
    const before = this.written.find(isSame);
    if (before !== undefined) {
      const lines = this.answer.getSetCookie();
      this.answer.delete("set-cookie");
      for (const one of lines) {
        if (one !== before.line) {
          this.answer.append("set-cookie", one);
        }
      }
    }
    this.answer.append("set-cookie", line);
    this.written = [
      ...this.written.filter((one) => !isSame(one)),
      { name, path, domain: options.domain, partitioned, line },
    ];
  }
}
