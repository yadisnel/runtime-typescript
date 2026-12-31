// `mail.smtp` and `mail.test`.
import type { Bytes } from "../bytes/bytes.ts";
import type { Call } from "../lang/calls.ts";
import { nanosOf, whole } from "../net/calls.ts";
import { numberOf } from "../net/native.ts";
import { pemOf } from "../net/tls.ts";
import { Duration } from "../time/duration.ts";
import { answered, answeredNow, CHECK, CLOSE, mailCall, NEW, SEND, VERIFY } from "./calls.ts";
import { type MailMessage, putMessage } from "./message.ts";

interface SendResult {
  messageId: string;
  accepted: string[];
  rejected: string[];
  /** Those of `rejected` that the server may take later: it answered from 400 to 499. */
  deferred: string[];
}

/**
 * What sends messages.
 * @example
 * ```ts
 * async function welcome(mailer: Mailer, to: string): Promise<void> {
 *   await mailer.send({ from: "shop@example.com", to, subject: "Welcome", text: "Hello." });
 * }
 * ```
 */
export abstract class Mailer {
  /**
   * Sends a message. The addresses that the server refuses are in `rejected`, and it is an error when it refuses
   * all of them.
   */
  abstract send(message: MailMessage): Promise<SendResult>;
  /** Connects and logs in. */
  abstract verify(): Promise<void>;
  /** Closes the connections that carry no message. */
  abstract close(): Promise<void>;
}

interface PasswordLogin {
  user: string;
  pass: string;
}

interface TokenLogin {
  user: string;
  oauth2Token: () => Promise<string>;
}

interface SmtpOptions {
  host: string;
  port?: i32;
  secure?: "tls" | "starttls" | "none";
  auth?: PasswordLogin | TokenLogin;
  pool?: i32;
  timeout?: Duration;
  dkim?: { domain: string; selector: string; privateKeyPem: string };
  tls?: { ca?: string | Bytes };
}

const TIMEOUT: Duration = Duration.seconds(30);
const POOL: i32 = 4;

/** The usual port of each kind of connection (RFC 8314, section 3.3), and its number for the crate. */
const TLS_PORT: i32 = 465;
const STARTTLS_PORT: i32 = 587;
const PLAIN_PORT: i32 = 25;

function kindOf(secure: "tls" | "starttls" | "none"): { kind: i64; port: i32 } {
  switch (secure) {
    case "tls":
      return { kind: 0, port: TLS_PORT };
    case "starttls":
      return { kind: 1, port: STARTTLS_PORT };
    case "none":
      return { kind: 2, port: PLAIN_PORT };
  }
}

function newMailer(options: SmtpOptions): i64 {
  const { kind, port } = kindOf(options.secure ?? "starttls");
  const { dkim } = options;
  const call = answeredNow(
    mailCall(NEW)
      .number(whole(options.port ?? port))
      .number(kind)
      .number(whole(options.pool ?? POOL))
      .number(nanosOf(options.timeout ?? TIMEOUT))
      .flag(dkim !== undefined)
      .text(options.host)
      .text(pemOf(options.tls?.ca))
      .text(dkim?.domain ?? "")
      .text(dkim?.selector ?? "")
      .text(dkim?.privateKeyPem ?? ""),
  );
  const id = call.numberAt(0);
  call.end();
  return id;
}

class SmtpMailer extends Mailer {
  readonly #id: i64;
  readonly #auth: PasswordLogin | TokenLogin | undefined;

  constructor(options: SmtpOptions) {
    super();
    this.#id = newMailer(options);
    this.#auth = options.auth;
  }

  /** A call of this mailer with its login. */
  async #call(operation: i64): Promise<Call> {
    const auth = this.#auth;
    const token = auth !== undefined && "oauth2Token" in auth ? await auth.oauth2Token() : "";
    const call = mailCall(operation).number(this.#id);
    if (auth === undefined) {
      return call.number(0).text("").text("");
    }
    return "pass" in auth
      ? call.number(1).text(auth.user).text(auth.pass)
      : call.number(2).text(auth.user).text(token);
  }

  override async send(message: MailMessage): Promise<SendResult> {
    const call = await answered(putMessage(await this.#call(SEND), message));
    const [messageId = "", ...addresses] = call.texts();
    const taken = numberOf(call.numberAt(0));
    const known = taken + numberOf(call.numberAt(1));
    call.end();
    return {
      messageId,
      accepted: addresses.slice(0, taken),
      rejected: addresses.slice(taken, known),
      deferred: addresses.slice(known),
    };
  }

  override async verify(): Promise<void> {
    (await answered(await this.#call(VERIFY))).end();
  }

  override async close(): Promise<void> {
    answeredNow(mailCall(CLOSE).number(this.#id)).end();
  }
}

/** A mailer that keeps its messages and sends none. A wrong message is the same error as in the others. */
class TestMailer extends Mailer {
  readonly sent: MailMessage[] = [];

  override async send(message: MailMessage): Promise<SendResult> {
    const call = answeredNow(putMessage(mailCall(CHECK), message));
    const [messageId = "", ...accepted] = call.texts();
    call.end();
    this.sent.push(message);
    return { messageId, accepted, rejected: [], deferred: [] };
  }

  override async verify(): Promise<void> {}

  override async close(): Promise<void> {}
}

/**
 * A mailer that uses a server of SMTP.
 * @example
 * ```ts
 * const mailer = mail.smtp({
 *   host: "smtp.example.com",
 *   auth: { user: "shop", pass: "a password" },
 * });
 * ```
 */
export function smtp(options: SmtpOptions): Mailer {
  return new SmtpMailer(options);
}

/**
 * A mailer for tests.
 * @example
 * ```ts
 * const mailer = mail.test();
 * await mailer.send({ from: "a@example.com", to: "b@example.com", subject: "Hello", text: "Hi." });
 * console.log(mailer.sent.length); // 1
 * ```
 */
export function test(): TestMailer {
  return new TestMailer();
}
