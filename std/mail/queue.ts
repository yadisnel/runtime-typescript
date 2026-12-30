// `mail.queue` (050 FR-005): the messages that a request leaves for a task (044 FR-010).
import { HashMap } from "../collections/structures/hashmap.ts";
import { type NatsBackend, type RedisBackend, type Task, task } from "../http/fn/task.ts";
import { error as report } from "../lang/console.ts";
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
interface Waiting extends Omit<MailMessage, "headers"> {
  headers?: [string, string][];
}

const NAME = "mail";

const FIRST_LASTING = 500;
/** The errors of a wrong message or a wrong option. */
const WRONG = ["ERR_MAIL_ADDRESS", "ERR_MAIL_CONFIG", "ERR_MAIL_MESSAGE"];

/** Whether the same message would fail again. */
function isLasting(error: unknown): boolean {
  return error instanceof MailError &&
    (error.status >= FIRST_LASTING || WRONG.includes(error.code));
}

function waiting({ headers, ...rest }: MailMessage): Waiting {
  return headers === undefined ? rest : { ...rest, headers: [...headers] };
}

function messageOf({ headers, ...rest }: Waiting): MailMessage {
  return headers === undefined ? rest : { ...rest, headers: new HashMap(headers) };
}

/** Sends a message. An error that another attempt does not solve goes to the log. */
async function deliver(mailer: Mailer, message: MailMessage): Promise<void> {
  try {
    const { messageId, rejected } = await mailer.send(message);
    if (rejected.length > 0) {
      report(`The server refused ${rejected.length} recipients of the message ${messageId}`);
    }
  } catch (error) {
    if (!isLasting(error)) {
      throw error;
    }
    report(error);
  }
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
  readonly #task: Task<Waiting>;

  constructor(mailer: Mailer, { retries, backend = "core", name = NAME }: QueueOptions) {
    const send = (message: Waiting): Promise<void> => deliver(mailer, messageOf(message));
    const shared = { queue: backend, name };
    this.#task = task(send, retries === undefined ? shared : { ...shared, retries });
  }

  /** Leaves a copy of a message. A wrong one is an error here, and not in the task. */
  async enqueue(message: MailMessage): Promise<void> {
    answeredNow(putMessage(mailCall(CHECK), message)).end();
    await this.#task.enqueue(waiting(message));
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
