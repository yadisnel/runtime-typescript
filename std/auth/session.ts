// `session`: who uses the program, in a sealed cookie or in a store with a random id in the cookie.

import * as hash from "../crypto/hash.ts";
import { token as randomToken } from "../crypto/random.ts";
import { json } from "../json/mod.ts";
import { Duration } from "../time/duration.ts";
import { type Middleware, middleware } from "../web/middleware.ts";
import { programSealer } from "./program_sealer.ts";
import type { RecordServer } from "./records.ts";
import { Sealer } from "./sealed.ts";
import type { Secret } from "./signed.ts";

/** The cookies of a request and of its answer, as `ctx.cookies` has them. */
export interface CookieJar {
  get(name: string): string | undefined;
  set(name: string, value: string, options?: { expires?: Date }): void;
  delete(name: string): void;
}

/** What a session needs of a `Ctx`. */
export interface SessionContext {
  readonly cookies: CookieJar;
}

/** What tells a session from the others, for what belongs to one of them. */
export interface SessionIdentity {
  /** The id of the session of a request, which is another one after `regenerate`; null when it has none. */
  id$(ctx: SessionContext): Promise<string | null>;
}

/** Where the server keeps the sessions. The name of a record is not the id of its cookie, but a hash of it. */
export interface SessionStore {
  load(name: string): Promise<string | null>;
  save(name: string, record: string, ttl: Duration): Promise<void>;
  /** Changes the record `name`, and says whether it was there. One that has been taken out stays out. */
  renew(name: string, record: string, ttl: Duration): Promise<boolean>;
  remove(name: string): Promise<void>;
}

/** How a session is kept: its cookie, its secret and how long it lasts. */
export interface SessionOptions {
  /**
   * The secret, or those of a rotation: the first one seals and all of them open. By default it is the one of the
   * program: the variable `RT_SECRET`, or a random one until the program ends.
   */
  secret?: Secret | Secret[];
  /** `__Host-session` by default. */
  cookie?: string;
  /** 7 days by default. */
  ttl?: Duration;
  /** Whether a session that is read lasts `ttl` more. */
  rolling?: boolean;
  /** Where the sessions are: in their cookies by default, or in a server of Redis, a database or another store. */
  store?: "cookie" | SessionStore | RecordServer;
}

const COOKIE = "__Host-session";
const DAYS = 7;
/** What a browser keeps of a cookie, with its name and its attributes. */
const LARGEST_COOKIE = 4096;
/** The room for `Path`, `Expires`, `HttpOnly`, `Secure` and `SameSite`. */
const ATTRIBUTES = 96;

/**
 * The error of a session that does not fit in a cookie.
 * @example
 * ```ts
 * function isTooLarge(error: unknown): boolean {
 *   return error instanceof SessionError;
 * }
 * ```
 */
export class SessionError extends Error {
  override code: string;

  constructor(message: string) {
    super(message);
    this.name = "SessionError";
    this.code = "ERR_SESSION_TOO_LARGE";
  }
}

/** A session as it is kept. The times are in milliseconds since 1970. */
interface Kept<S> {
  id: string;
  data: S;
  created: number;
  expires: number;
}

/** The record of `text`; null for one of a program whose sessions had another type. */
function recordOf<S>(text: string): Kept<S> | null {
  const read = json.tryParse<Kept<S>>(text);
  return read.ok ? read.value : null;
}

function sealerOf(secret: Secret | Secret[] | undefined, use: string): () => Sealer {
  if (secret === undefined) {
    return programSealer(use);
  }
  const sealer = new Sealer(Array.isArray(secret) ? secret : [secret], use);
  return () => sealer;
}

function storeOf(given: "cookie" | SessionStore | RecordServer): SessionStore | null {
  if (given === "cookie") {
    return null;
  }
  return "records$" in given ? given.records$("session") : given;
}

/**
 * Reads, starts and ends the session of a request.
 * @example
 * ```ts
 * interface Account { userId: number }
 * const accounts = session<Account>({ secret: "a secret of thirty-two characters" });
 * async function signOut(ctx: SessionContext): Promise<void> {
 *   await accounts.destroy(ctx);
 * }
 * ```
 */
export class SessionManager<S> implements SessionIdentity {
  readonly #sealer: () => Sealer;
  readonly #cookie: string;
  readonly #ttl: Duration;
  readonly #isRolling: boolean;
  readonly #store: SessionStore | null;

  constructor(options: SessionOptions = {}) {
    this.#cookie = options.cookie ?? COOKIE;
    this.#sealer = sealerOf(options.secret, `session ${this.#cookie}`);
    this.#ttl = options.ttl ?? Duration.days(DAYS);
    this.#isRolling = options.rolling ?? false;
    this.#store = storeOf(options.store ?? "cookie");
  }

  /** The session of the request; null when it has none, and when it ended. */
  async read(ctx: SessionContext): Promise<S | null> {
    const found = await this.#find(ctx);
    if (found === null) {
      return null;
    }
    const { record, isOld } = found;
    const left = record.expires - Date.now();
    // One that is read many times is written again only when half of its time has gone by.
    const isRenewed = this.#isRolling && left < this.#ttl.totalMillis() / 2;
    if (isRenewed || isOld) {
      const expires = isRenewed ? Date.now() + this.#ttl.totalMillis() : record.expires;
      if (!await this.#renew(ctx, { ...record, expires })) {
        return null;
      }
    }
    return record.data;
  }

  /** Puts `data` in the session, or in a new one. */
  async write(ctx: SessionContext, data: S): Promise<void> {
    const before = (await this.#find(ctx))?.record;
    const now = Date.now();
    const expires = now + this.#ttl.totalMillis();
    if (before === undefined || !await this.#renew(ctx, { ...before, data, expires })) {
      await this.#keep(ctx, { id: randomToken(), data, created: now, expires });
    }
  }

  async destroy(ctx: SessionContext): Promise<void> {
    // Also a record that the program no longer reads, as one from before a deployment that changed its type.
    const opened = this.#store === null ? null : this.#opened(ctx);
    if (opened !== null) {
      await this.#store?.remove(nameOf(opened.text));
    }
    ctx.cookies.delete(this.#cookie);
  }

  /** Gives the session another id, so that one that somebody knew from before the sign-in is of no use. */
  async regenerate(ctx: SessionContext): Promise<void> {
    const found = await this.#find(ctx);
    if (found !== null) {
      await this.#keep(ctx, { ...found.record, id: randomToken() });
      await this.#store?.remove(nameOf(found.record.id));
    }
  }

  async id$(ctx: SessionContext): Promise<string | null> {
    return (await this.#find(ctx))?.record.id ?? null;
  }

  /** Puts the session of the request in the state of its context. */
  middleware(): Middleware<object, { session: S | null }> {
    return middleware<object, { session: S | null }>(async (ctx, next) => {
      ctx.set("session", await this.read(ctx));
      return await next();
    });
  }

  /** What the cookie of the request seals: a session, or its id in the store. */
  #opened(ctx: SessionContext): { text: string; isOld: boolean } | null {
    const cookie = ctx.cookies.get(this.#cookie);
    return cookie === undefined ? null : this.#sealer().open(cookie);
  }

  /** The session of the cookie when it has not ended, and whether it is of an old secret. */
  async #find(ctx: SessionContext): Promise<{ record: Kept<S>; isOld: boolean } | null> {
    const opened = this.#opened(ctx);
    if (opened === null) {
      return null;
    }
    const text = this.#store === null ? opened.text : await this.#store.load(nameOf(opened.text));
    const record = text === null ? null : recordOf<S>(text);
    return record === null || record.expires <= Date.now() ? null : { record, isOld: opened.isOld };
  }

  async #keep(ctx: SessionContext, record: Kept<S>): Promise<void> {
    const text = JSON.stringify(record);
    await this.#store?.save(nameOf(record.id), text, timeOf(record.expires));
    this.#give(ctx, record, text);
  }

  /** Keeps a session that was there. It says no when another request has ended it since this one read it. */
  async #renew(ctx: SessionContext, record: Kept<S>): Promise<boolean> {
    const text = JSON.stringify(record);
    const isThere = await this.#store?.renew(nameOf(record.id), text, timeOf(record.expires));
    if (isThere === false) {
      return false;
    }
    this.#give(ctx, record, text);
    return true;
  }

  /** Puts in the cookie the session `text`, or its id when it is in the store. */
  #give(ctx: SessionContext, record: Kept<S>, text: string): void {
    const value = this.#sealer().seal(this.#store === null ? text : record.id);
    if (this.#cookie.length + value.length + ATTRIBUTES > LARGEST_COOKIE) {
      throw new SessionError("the session does not fit in a cookie: give it a store");
    }
    ctx.cookies.set(this.#cookie, value, { expires: new Date(record.expires) });
  }
}

/** What is left until `expires`. */
function timeOf(expires: number): Duration {
  return Duration.millis(expires - Date.now());
}

/** The name of a session in its store. Who reads the store cannot use the sessions that it has. */
function nameOf(id: string): string {
  return hash.sha256(id).toBase64(true);
}

/**
 * The sessions of an application, kept in a signed cookie or in a store.
 * @example
 * ```ts
 * interface Account { userId: number }
 * const accounts = session<Account>({ secret: "a secret of thirty-two characters" });
 * async function signIn(ctx: SessionContext, userId: number): Promise<void> {
 *   await accounts.write(ctx, { userId });
 * }
 * ```
 */
export function session<S>(options: SessionOptions = {}): SessionManager<S> {
  return new SessionManager<S>(options);
}
