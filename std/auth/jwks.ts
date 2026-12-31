// `jwks`: the keys of an issuer (RFC 7517), brought when they are needed and kept for a while.

import { shared } from "../core/as_core.ts";
import { keysOf } from "./jwk_set.ts";
import type { JwksSource } from "./jwt.ts";
import type { JwtKey, PemKey } from "./jwt_keys.ts";

/**
 * The error of a set that cannot be had.
 * @example
 * ```ts
 * function isDown(error: unknown): boolean {
 *   return error instanceof JwksError;
 * }
 * ```
 */
export class JwksError extends Error {
  override code: string;

  constructor(url: string) {
    super(`the keys of ${url} cannot be had`);
    this.name = "JwksError";
    this.code = "ERR_JWKS_UNAVAILABLE";
  }
}

/** The shortest time between two requests of a set that is already had, in milliseconds. */
const LEAST_WAIT = 30_000;

/** The keys of an address, which `load` brings. */
export class KeyCache implements JwksSource {
  readonly url: string;
  readonly #ttl: number;
  readonly #load: (url: string) => Promise<string>;
  readonly #now: () => number;
  #keys: PemKey[] | null = null;
  #loadedAt = 0;
  #askedAt = Number.NEGATIVE_INFINITY;
  #loading: Promise<void> | null = null;

  constructor(
    url: string,
    ttl: number,
    load: (url: string) => Promise<string>,
    now: () => number = Date.now,
  ) {
    this.url = url;
    this.#ttl = ttl;
    this.#load = load;
    this.#now = now;
  }

  async find(kid: string | undefined): Promise<JwtKey[]> {
    // The first set is asked for at once. Another one waits, so that neither tokens with invented names nor an issuer
    // that does not answer make a request each time.
    const isWanted = this.#age() >= this.#ttl || !this.#has(kid);
    const isTime = this.#now() - this.#askedAt >= LEAST_WAIT;
    if (this.#keys === null || this.#loading !== null || (isWanted && isTime)) {
      await this.#refresh();
    }
    const keys = this.#keys;
    if (keys === null || this.#age() >= this.#ttl * 2) {
      throw new JwksError(this.url);
    }
    return keys;
  }

  #age(): number {
    return this.#now() - this.#loadedAt;
  }

  #has(kid: string | undefined): boolean {
    return kid === undefined || this.#keys?.some((key) => key.kid === kid) === true;
  }

  /** Brings the set again, once for all that wait for it. */
  async #refresh(): Promise<void> {
    this.#loading ??= shared(() => this.#bring());
    await this.#loading;
  }

  async #bring(): Promise<void> {
    this.#askedAt = this.#now();
    let keys: PemKey[] | null = null;
    try {
      keys = keysOf(await this.#load(this.url));
    } catch {
      // The keys from before are good until twice their time: `find` says when they are not.
      return;
    } finally {
      this.#loading = null;
    }
    if (keys !== null) {
      this.#keys = keys;
      this.#loadedAt = this.#now();
    }
  }
}
