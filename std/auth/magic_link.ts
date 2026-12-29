// The magic links of `magicLink` (047 FR-009), without the email: a token that works once, for some minutes, and only in
// the browser that asked for it.

import { sha256 } from "../crypto/hash.ts";
import { token as randomToken } from "../crypto/random.ts";
import { Duration } from "../time/duration.ts";
import { is } from "../validate/mod.ts";
import { Sealer } from "./sealed.ts";
import type { SessionContext } from "./session.ts";
import type { Secret } from "./signed.ts";

/** Where the server keeps the links that wait for their click. */
export interface LinkStore {
  save(name: string, record: string, ttl: Duration): Promise<void>;
  /** The record named `name`, which is no longer there afterwards. Of two that ask at once only one has it. */
  take(name: string): Promise<string | null>;
}

interface Link {
  email: string;
  until: number;
}

const COOKIE = "__Host-magic-link";
const MINUTES = 15;

/** The name of a link in its store, which does not say its token. */
function nameOf(token: string): string {
  return sha256(token).toBase64(true);
}

export class MagicLinks {
  readonly #store: LinkStore;
  readonly #sealer: Sealer;

  constructor(store: LinkStore, secrets: readonly Secret[]) {
    this.#store = store;
    this.#sealer = new Sealer(secrets, "magic link");
  }

  /** The token of a new link for `email`. */
  async begin(ctx: SessionContext, email: string): Promise<string> {
    const token = randomToken();
    const ttl = Duration.minutes(MINUTES);
    const until = Date.now() + ttl.totalMillis();
    const link: Link = { email, until };
    await this.#store.save(nameOf(token), JSON.stringify(link), ttl);
    ctx.cookies.set(COOKIE, this.#sealer.seal(nameOf(token)), { expires: new Date(until) });
    return token;
  }

  /** The address that asked for the link of `token`; null for a link of another browser, used or old. */
  async verify(ctx: SessionContext, token: string): Promise<string | null> {
    const cookie = ctx.cookies.get(COOKIE);
    const name = nameOf(token);
    // Before the store is touched, so that what opens the links of an email to look at them does not use them up.
    if (cookie === undefined || this.#sealer.open(cookie)?.text !== name) {
      return null;
    }
    ctx.cookies.delete(COOKIE);
    const record = await this.#store.take(name);
    const link: unknown = record === null ? null : JSON.parse(record);
    return is<Link>(link) && link.until > Date.now() ? link.email : null;
  }
}
