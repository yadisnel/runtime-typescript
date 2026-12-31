// `mail.queue`: the messages that a request leaves for a task.
import { HashMap } from "../collections/structures/hashmap.ts";
import { type NatsBackend, type RedisBackend, type Task, task } from "../http/fn/task.ts";
import { LONGEST } from "../http/own_runs.ts";
import { error as report } from "../lang/console.ts";
import { Duration } from "../time/duration.ts";
import { answeredNow, CHECK, mailCall } from "./calls.ts";
import { MailError } from "./errors.ts";
import type { Mailer } from "./mailer.ts";
import { type MailMessage, putMessage } from "./message.ts";

interface QueueOptions {
  /** How many times a message is tried again: 3 by default. */
  retries?: i32;
  /** Where the messages wait: in the core, by default, or in a server that the processes share. */
  backend?: "core" | RedisBackend | NatsBackend;
  /** What the queue is called in that server: `mail` by default. */
  name?: string;
}

/** A message as it waits, with its headers in a form that every queue takes. */
interface Stored extends Omit<MailMessage, "headers"> {
  headers?: [string, string][];
}

interface Waiting {
  message: Stored;
  /** How many times it has gone to some of its recipients and not to others, who had to wait. */
  round: i32;
}

const NAME = "mail";
const RETRIES: i32 = 3;
/** The wait before the second attempt. Each one after it is twice as long, as in every task. */
const FIRST_WAIT = Duration.seconds(1);

const FIRST_LASTING = 500;
/** The errors of a wrong message or a wrong option. */
const WRONG = ["ERR_MAIL_ADDRESS", "ERR_MAIL_CONFIG", "ERR_MAIL_MESSAGE"];

/** Whether the same message would fail again. */
function isLasting(error: unknown): boolean {
  return error instanceof MailError &&
    (error.status >= FIRST_LASTING || WRONG.includes(error.code));
}

function stored({ headers, ...rest }: MailMessage): Stored {
  return headers === undefined ? rest : { ...rest, headers: [...headers] };
}

function messageOf({ headers, ...rest }: Stored): MailMessage {
  return headers === undefined ? rest : { ...rest, headers: new HashMap(headers) };
}

/** The wait before the attempt that follows `round` others. */
function waitAfter(round: i32): Duration {
  return Duration.millis(Math.min(FIRST_WAIT.totalMillis() * 2 ** round, LONGEST.totalMillis()));
}

/**
 * Sends messages outside the request that asks for them.
 * @example
 * ```ts
 * async function remind(queue: MailQueue, to: string): Promise<void> {
 *   await queue.enqueue({ from: "shop@example.com", to, subject: "Your cart", text: "It waits for you." });
 * }
 * ```
 */
export class MailQueue {
  readonly #mailer: Mailer;
  readonly #retries: i32;
  readonly #task: Task<Waiting>;

  constructor(mailer: Mailer, { retries = RETRIES, backend = "core", name = NAME }: QueueOptions) {
    this.#mailer = mailer;
    this.#retries = retries;
    this.#task = task(
      (one: Waiting): Promise<void> => this.#deliver(one),
      { queue: backend, name, retries, backoff: FIRST_WAIT },
    );
  }

  /** Sends a message. An error that another attempt does not solve goes to the log. */
  async #deliver({ message, round }: Waiting): Promise<void> {
    try {
      const { messageId, rejected, deferred } = await this.#mailer.send(messageOf(message));
      const isLast = round >= this.#retries;
      const lost = rejected.length - (isLast ? 0 : deferred.length);
      if (lost > 0) {
        report(`The server refused ${lost} recipients of the message ${messageId}`);
      }
      // The others have it already, so it goes again only to those who had to wait.
      if (deferred.length > 0 && !isLast) {
        await this.#task.enqueue(
          { message: { ...message, recipients: deferred }, round: round + 1 },
          { delay: waitAfter(round) },
        );
      }
    } catch (error) {
      if (!isLasting(error)) {
        throw error;
      }
      report(error);
    }
  }

  /** Leaves a copy of a message. A wrong one is an error here, and not in the task. */
  async enqueue(message: MailMessage): Promise<void> {
    answeredNow(putMessage(mailCall(CHECK), message)).end();
    await this.#task.enqueue({ message: stored(message), round: 0 });
  }
}

/**
 * A queue that sends the emails after the answer and tries again when the server fails.
 * @example
 * ```ts
 * const queue = mail.queue(mail.test(), { retries: 5 });
 * async function confirm(to: string): Promise<void> {
 *   await queue.enqueue({ from: "shop@example.com", to, subject: "Your order", text: "It is on its way." });
 * }
 * ```
 */
export function queue(mailer: Mailer, options: QueueOptions = {}): MailQueue {
  return new MailQueue(mailer, options);
}
