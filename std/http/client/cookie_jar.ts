// The cookies that a client keeps from the answers and sends in its requests (RFC 6265, section 5).
import { isIP } from "../../net/ip.ts";
import { cookieDate } from "./cookie_date.ts";

const MILLISECONDS = 1000;
const ROOT = "/";
/** The most cookies of a jar and of a host (RFC 6265, section 6.1), and the most bytes of one. */
const MOST = 3000;
const MOST_OF_A_HOST = 50;
const LONGEST = 4096;

/** A cookie that a server gave. */
export interface Cookie {
  readonly name: string;
  readonly value: string;
  /** The host it goes to, without a dot before it. */
  readonly domain: string;
  /** Whether it goes to that host only, and not to the ones under it. */
  readonly hostOnly: boolean;
  readonly path: string;
  /** Whether it goes only over TLS, or to this machine. */
  readonly secure: boolean;
  readonly httpOnly: boolean;
  /** The milliseconds since 1970 at which it ends; without them, it ends with the jar. */
  readonly expires?: number;
}

/** What `toJSON` gives and `fromJSON` takes, with the oldest cookie first. */
export interface CookieJarData {
  readonly cookies: readonly Cookie[];
}

interface Attributes {
  domain: string;
  path: string;
  isSecure: boolean;
  isHttpOnly: boolean;
  expires: number | undefined;
  maxAge: number | undefined;
}

/** The whole seconds of a `Max-Age`, or nothing for another text. */
function secondsOf(text: string): number | undefined {
  const digits = text.startsWith("-") ? text.slice(1) : text;
  for (let at: i32 = 0; at < digits.length; at += 1) {
    const sign = digits.charAt(at);
    if (sign < "0" || sign > "9") {
      return undefined;
    }
  }
  return digits === "" ? undefined : Number(text);
}

/** The path of a cookie that says none: the one of the URL up to its last `/`. */
function folderOf(path: string): string {
  const last = path.lastIndexOf("/");
  return last <= 0 ? ROOT : path.slice(0, last);
}

function attributesOf(parts: string[], folder: string): Attributes {
  const found: Attributes = {
    domain: "",
    path: folder,
    isSecure: false,
    isHttpOnly: false,
    expires: undefined,
    maxAge: undefined,
  };
  for (const part of parts) {
    const equals = part.indexOf("=");
    const value = equals < 0 ? "" : part.slice(equals + 1).trim();
    switch ((equals < 0 ? part : part.slice(0, equals)).trim().toLowerCase()) {
      case "expires":
        found.expires = cookieDate(value) ?? found.expires;
        break;
      case "max-age":
        found.maxAge = secondsOf(value) ?? found.maxAge;
        break;
      case "domain":
        found.domain = value === ""
          ? found.domain
          : (value.startsWith(".") ? value.slice(1) : value).toLowerCase();
        break;
      case "path":
        found.path = value.startsWith(ROOT) ? value : folder;
        break;
      case "secure":
        found.isSecure = true;
        break;
      case "httponly":
        found.isHttpOnly = true;
        break;
      default:
        break;
    }
  }
  return found;
}

function isUnder(host: string, domain: string): boolean {
  return host === domain || (host.endsWith(`.${domain}`) && !isAddress(host));
}

function isAddress(host: string): boolean {
  return host.startsWith("[") || isIP(host) !== 0;
}

function isInPath(path: string, folder: string): boolean {
  return path === folder || path.startsWith(folder.endsWith(ROOT) ? folder : `${folder}/`);
}

/** Whether what goes to the URL stays secret: over TLS, or inside this machine. */
function isPrivate(url: URL): boolean {
  const host = url.hostname;
  return url.protocol === "https:" ||
    url.protocol === "wss:" ||
    host === "localhost" ||
    host.endsWith(".localhost") ||
    host === "[::1]" ||
    (host.startsWith("127.") && isAddress(host));
}

function hasControl(text: string): boolean {
  for (let at: i32 = 0; at < text.length; at += 1) {
    const code = text.charCodeAt(at);
    if ((code < 0x20 && code !== 0x09) || code === 0x7f) {
      return true;
    }
  }
  return false;
}

/** What the name of a cookie promises about it. */
function keepsItsName(cookie: Cookie): boolean {
  const name = cookie.name.toLowerCase();
  if (name.startsWith("__host-")) {
    return cookie.secure && cookie.hostOnly && cookie.path === ROOT;
  }
  return !name.startsWith("__secure-") || cookie.secure;
}

/** The cookie of a `Set-Cookie` that came from `url`, or nothing when a client does not keep it. */
function cookieOf(url: URL, line: string, now: number): Cookie | undefined {
  const [pair = "", ...rest] = line.split(";");
  const equals = pair.indexOf("=");
  const name = equals < 0 ? "" : pair.slice(0, equals).trim();
  const value = pair.slice(equals + 1).trim();
  if (name === "" || name.length + value.length > LONGEST || hasControl(line)) {
    return undefined;
  }
  const host = url.hostname;
  const { domain, path, isSecure, isHttpOnly, expires, maxAge } = attributesOf(
    rest,
    folderOf(url.pathname),
  );
  // A name without a dot, such as `com`, has hosts of different owners under it.
  const isOfAll = domain !== host && !domain.includes(".");
  if (domain !== "" && (isOfAll || !isUnder(host, domain))) {
    return undefined;
  }
  const end = maxAge === undefined ? expires : now + maxAge * MILLISECONDS;
  const lasting: Cookie = {
    name,
    value,
    domain: domain === "" ? host : domain,
    hostOnly: domain === "",
    path,
    secure: isSecure,
    httpOnly: isHttpOnly,
  };
  const cookie: Cookie = end === undefined ? lasting : { ...lasting, expires: end };
  return (isSecure && !isPrivate(url)) || !keepsItsName(cookie) ? undefined : cookie;
}

/** Whether `cookie` would be sent with the secure one `kept`, or in its place. Nobody knows who wrote it over HTTP. */
function hides(cookie: Cookie, kept: Cookie): boolean {
  return kept.secure &&
    kept.name === cookie.name &&
    (isUnder(kept.domain, cookie.domain) || isUnder(cookie.domain, kept.domain)) &&
    isInPath(cookie.path, kept.path);
}

/** The cookies without the one that leaves when they are more than `most`: the oldest, and a secure one the last. */
function fitting(cookies: Cookie[], all: Cookie[], most: number): Cookie[] {
  if (cookies.length <= most) {
    return all;
  }
  const extra = cookies.find((one) => !one.secure) ?? cookies[0];
  return all.filter((one) => one !== extra);
}

function isAlive(cookie: Cookie, now: number): boolean {
  return cookie.expires === undefined || cookie.expires > now;
}

function isSame(one: Cookie, other: Cookie): boolean {
  return one.name === other.name &&
    one.domain === other.domain &&
    one.path === other.path &&
    one.hostOnly === other.hostOnly;
}

/**
 * The cookies of a client. It has the ones of every host, and gives each request its own.
 * @example
 * ```ts
 * const jar = new CookieJar();
 * jar.set("https://example.com/", "session=a1; Path=/");
 * console.log(jar.get("https://example.com/account").length); // 1
 * console.log(jar.get("https://example.org/").length); // 0
 * ```
 */
export class CookieJar {
  /** The oldest first. */
  #cookies: Cookie[] = [];

  /** The cookies that a request to `url` sends, the ones of the longest path first and then the oldest. */
  get(url: string | URL): Cookie[] {
    const { hostname, pathname } = new URL(url);
    const isSecret = isPrivate(new URL(url));
    const now = Date.now();
    this.#cookies = this.#cookies.filter((cookie) => isAlive(cookie, now));
    return this.#cookies
      .filter((cookie) =>
        (cookie.hostOnly ? hostname === cookie.domain : isUnder(hostname, cookie.domain)) &&
        isInPath(pathname, cookie.path) &&
        (isSecret || !cookie.secure))
      .toSorted((one, other) => other.path.length - one.path.length);
  }

  /** Keeps the cookie of a `Set-Cookie` that came from `url`. One that a browser would not keep is passed over. */
  set(url: string | URL, setCookie: string): void {
    const now = Date.now();
    const from = new URL(url);
    const cookie = cookieOf(from, setCookie, now);
    if (cookie === undefined) {
      return;
    }
    const before = this.#cookies.filter((one) => isAlive(one, now));
    if (!isPrivate(from) && before.some((one) => hides(cookie, one))) {
      return;
    }
    const at = before.findIndex((one) => isSame(one, cookie));
    const kept = at < 0 ? [...before, cookie] : before.with(at, cookie);
    const alive = kept.filter((one) => isAlive(one, now));
    const ofHost = alive.filter((one) => one.domain === cookie.domain);
    const fits = fitting(ofHost, alive, MOST_OF_A_HOST);
    this.#cookies = fitting(fits, fits, MOST);
  }

  clear(): void {
    this.#cookies = [];
  }

  /** Every cookie that has not ended, also the ones that end with the jar. */
  toJSON(): CookieJarData {
    const now = Date.now();
    return { cookies: this.#cookies.filter((cookie) => isAlive(cookie, now)) };
  }

  static fromJSON(data: CookieJarData): CookieJar {
    const jar = new CookieJar();
    jar.#cookies = data.cookies.slice(-MOST);
    return jar;
  }
}
