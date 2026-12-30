// The messages of `rt:nats` (037 FR-001, FR-005).
import type { Bytes } from "../bytes/bytes.ts";
import type { Duration } from "../time/duration.ts";
import { validate } from "../web/validated.ts";
import { doneNow, natsCall, PUBLISH, putData, putHeaders, type Received } from "./calls.ts";
import { NatsError } from "./errors.ts";
import { countPublished } from "./observed.ts";

interface PublishOptions {
  headers?: Headers;
  reply?: string;
}

export function publish(
  client: i64,
  subject: string,
  data: string | Bytes,
  { headers, reply }: PublishOptions = {},
): void {
  const call = natsCall(PUBLISH).number(client).flag(reply !== undefined).text(subject);
  doneNow(putData(putHeaders(call.text(reply ?? ""), headers), data));
  countPublished();
}

/** The content of a message as a `T`, which it is checked to be. */
function contentAs<T>(data: Bytes): T {
  return validate<T>(JSON.parse(data.toText()));
}

/**
 * A message of a subject.
 * @example
 * ```ts
 * function answer(message: NatsMessage): void {
 *   message.respond(`you said ${message.text()}`);
 * }
 * ```
 */
export class NatsMessage {
  readonly subject: string;
  readonly data: Bytes;
  readonly headers: Headers;
  /** Where a reply goes, or `null` when nobody waits for one. */
  readonly reply: string | null;
  readonly #client: i64;

  constructor(client: i64, { subject, data, headers, reply }: Received) {
    this.#client = client;
    this.subject = subject;
    this.data = data;
    this.headers = headers;
    this.reply = reply;
  }

  text(): string {
    return this.data.toText();
  }

  json<T>(): T {
    return contentAs<T>(this.data);
  }

  respond(data: string | Bytes): void {
    if (this.reply === null) {
      throw new NatsError("nobody waits for a reply to this message", "ERR_NATS_NO_REPLY");
    }
    publish(this.#client, this.reply, data);
  }
}

/** Where a message is in its stream. */
interface Place {
  seq: i64;
  deliveries: i64;
}

/**
 * A message of a consumer, which waits for its acknowledgement.
 * @example
 * ```ts
 * import { Duration } from "rt:time";
 * function handle(message: JsMessage): void {
 *   if (message.deliveries > 3) {
 *     message.term();
 *   } else {
 *     message.nak(Duration.seconds(5));
 *   }
 * }
 * ```
 */
export class JsMessage {
  readonly subject: string;
  readonly data: Bytes;
  readonly headers: Headers;
  /** The number of the message in the stream. */
  readonly seq: i64;
  /** How many times it was delivered, with this one. */
  readonly deliveries: i64;
  readonly #client: i64;
  readonly #reply: string;

  constructor(client: i64, received: Received, { seq, deliveries }: Place) {
    this.#client = client;
    this.#reply = received.reply ?? "";
    this.subject = received.subject;
    this.data = received.data;
    this.headers = received.headers;
    this.seq = seq;
    this.deliveries = deliveries;
  }

  text(): string {
    return this.data.toText();
  }

  json<T>(): T {
    return contentAs<T>(this.data);
  }

  /** The message is done. */
  ack(): void {
    publish(this.#client, this.#reply, "+ACK");
  }

  /** The server sends the message again, after `delay` when there is one. */
  nak(delay?: Duration): void {
    const content = delay === undefined ? "-NAK" : `-NAK {"delay":${delay.totalNanos}}`;
    publish(this.#client, this.#reply, content);
  }

  /** The program still works on the message, so the time to acknowledge it starts again. */
  working$(): void {
    publish(this.#client, this.#reply, "+WPI");
  }

  /** The server never sends the message again. */
  term(): void {
    publish(this.#client, this.#reply, "+TERM");
  }
}
