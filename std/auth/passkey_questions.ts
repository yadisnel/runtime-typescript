// What a program has asked the browsers to do with a passkey. Each question has one answer, right or wrong, of the
// browser and the session that it was for.

import { Bytes } from "../bytes/bytes.ts";
import { run } from "../crypto/call.ts";
import { sha256 } from "../crypto/hash.ts";
import { hkdf } from "../crypto/kdf.ts";
import { PROCESS_KEY } from "../crypto/native.ts";
import { token as randomToken } from "../crypto/random.ts";
import type { Duration } from "../time/duration.ts";
import { is } from "../validate/mod.ts";
import { PasskeyError } from "./passkey_ceremony.ts";
import { processRecords } from "./process_links.ts";
import type { RecordServer } from "./records.ts";
import type { SessionContext, SessionIdentity } from "./session.ts";

export type Ceremony = "register" | "authenticate";

/** What a program asks for. */
export interface Question {
  readonly kind: Ceremony;
  readonly challenge: string;
  readonly isVerificationRequired: boolean;
}

/** A question in its store. */
interface Waiting extends Question {
  /** A hash of what the cookie of the browser has. */
  readonly browser: string;
  readonly until: number;
}

const USE = "passkey";
const COOKIE = "__Host-passkey";
/** What the cookie has between the process that asked and the value of the browser. */
const BETWEEN = ".";
const PLACE_LENGTH = 9;

const inProcess = processRecords(USE);

let known: string | undefined;

/** What tells this process from the others, the same in all its cores. */
function thisProcess(): string {
  known ??= hkdf(
    "sha256",
    run(PROCESS_KEY, [], []),
    Bytes.empty(),
    "rt:auth passkey questions",
    PLACE_LENGTH,
  ).toBase64(true);
  return known;
}

/** A name that does not say what it is made of, so that who reads the store cannot answer for anybody. */
function nameOf(what: "browser" | "session", value: string): string {
  return sha256(`${what} ${value}`).toBase64(true);
}

function nobodyWaits(): PasskeyError {
  const why = "nobody waits for this answer: it is late, a second one, or of another session";
  return new PasskeyError(why, "ERR_PASSKEY_CEREMONY");
}

export class Questions {
  readonly #sessions: SessionIdentity;
  readonly #server: RecordServer | undefined;

  constructor(sessions: SessionIdentity, server: RecordServer | undefined) {
    this.#sessions = sessions;
    this.#server = server;
  }

  /** Which process has the questions; empty when any may get to them. */
  #place(): string {
    return this.#server === undefined ? thisProcess() : "";
  }

  /** A session has a place for one question, however many times it asks. */
  async #nameFor(ctx: SessionContext, browser: string): Promise<string> {
    const session = await this.#sessions.id$(ctx);
    return session === null ? nameOf("browser", browser) : nameOf("session", session);
  }

  /** Notes `question`, which waits for its answer for `patience`. */
  async ask(ctx: SessionContext, question: Question, patience: Duration): Promise<void> {
    const browser = randomToken();
    const until = Date.now() + patience.totalMillis();
    const waiting: Waiting = { ...question, browser: nameOf("browser", browser), until };
    const store = this.#server?.records$(USE) ?? inProcess;
    await store.save(await this.#nameFor(ctx, browser), JSON.stringify(waiting), patience);
    const value = `${this.#place()}${BETWEEN}${browser}`;
    ctx.cookies.set(COOKIE, value, { expires: new Date(until) });
  }

  /** The question that the browser answers, which no other answer finds. */
  async take(ctx: SessionContext, kind: Ceremony): Promise<Question> {
    const cookie = ctx.cookies.get(COOKIE) ?? "";
    ctx.cookies.delete(COOKIE);
    const at = cookie.indexOf(BETWEEN);
    const browser = cookie.slice(at + 1);
    if (at < 0 || browser === "") {
      throw nobodyWaits();
    }
    if (cookie.slice(0, at) !== this.#place()) {
      const why =
        "another process asked for this answer: give `passkey.server` a store that the replicas share";
      throw new PasskeyError(why, "ERR_PASSKEY_STORE");
    }
    const store = this.#server?.records$(USE) ?? inProcess;
    const record = await store.take(await this.#nameFor(ctx, browser));
    const waiting: unknown = record === null ? null : JSON.parse(record);
    if (
      !is<Waiting>(waiting) ||
      waiting.kind !== kind ||
      waiting.browser !== nameOf("browser", browser) ||
      waiting.until <= Date.now()
    ) {
      throw nobodyWaits();
    }
    return waiting;
  }
}
