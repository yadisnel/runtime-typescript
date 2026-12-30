// The magic links of `magicLink` (047 FR-009), without the email: a token that works once, for some minutes, and only in
// the browser that asked for it.

import { sha256 } from "../crypto/hash.ts";
import { token as randomToken } from "../crypto/random.ts";
import { Duration } from "../time/duration.ts";
import { is } from "../validate/mod.ts";
import type { Sealer } from "./sealed.ts";
import type { SessionContext } from "./session.ts";

/** Where the server keeps the links that wait for their click. */
export interface LinkStore {
  save(name: string, record: string, ttl: Duration): Promise<void>;
  /** The record named `name`, which is no longer there afterwards. Of two that ask at once only one has it. */
  take(name: string): Promise<string | null>;
}

/** What a link says of who opened it. */
export interface Opened {
  email: string;
  /** The path of the site that `send` gave for after the sign-in. */
  redirectTo?: string;
}

interface Link extends Opened {
  until: number;
}

export interface LinkPlace {
  /** The page of the program that verifies the token, which it gets in its parameter `token`. */
  url: string;
  redirectTo?: string;
}

/** The parameter of the link that has the token. */
const PARAMETER = "token";
const COOKIE = "__Host-magic-link";
const MINUTES = 15;

/** The name of a link in its store, which does not say its token. */
function nameOf(token: string): string {
  return sha256(token).toBase64(true);
}

/** `path` in the site of `page`. Another site in a link that the program sends would have its trust. */
function pathIn(page: URL, path: string): string {
  const { origin, pathname, search, hash } = new URL(path, page);
  if (origin !== page.origin) {
    throw new TypeError(`${JSON.stringify(path)} is not a path of ${page.origin}`);
  }
  return pathname + search + hash;
}

export class MagicLinks {
  readonly #store: LinkStore;
  readonly #sealer: () => Sealer;

  constructor(store: LinkStore, sealer: () => Sealer) {
    this.#store = store;
    this.#sealer = sealer;
  }

  /** The URL of a new link for `email`. */
  async begin(ctx: SessionContext, email: string, place: LinkPlace): Promise<string> {
    const url = new URL(place.url);
    const { redirectTo } = place;
    const token = randomToken();
    const ttl = Duration.minutes(MINUTES);
    const until = Date.now() + ttl.totalMillis();
    const link: Link = redirectTo === undefined
      ? { email, until }
      : { email, until, redirectTo: pathIn(url, redirectTo) };
    await this.#store.save(nameOf(token), JSON.stringify(link), ttl);
    ctx.cookies.set(COOKIE, this.#sealer().seal(nameOf(token)), { expires: new Date(until) });
    url.searchParams.set(PARAMETER, token);
    return url.href;
  }

  /** Who asked for the link of `token`; null for a link of another browser, used or old. */
  async verify(ctx: SessionContext, token: string): Promise<Opened | null> {
    const cookie = ctx.cookies.get(COOKIE);
    const name = nameOf(token);
    // Before the store is touched, so that what opens the links of an email to look at them does not use them up.
    if (cookie === undefined || this.#sealer().open(cookie)?.text !== name) {
      return null;
    }
    ctx.cookies.delete(COOKIE);
    const record = await this.#store.take(name);
    const link: unknown = record === null ? null : JSON.parse(record);
    if (!is<Link>(link) || link.until <= Date.now()) {
      return null;
    }
    const { email, redirectTo } = link;
    return redirectTo === undefined ? { email } : { email, redirectTo };
  }
}
