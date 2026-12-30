// `nats.connect` and its client (037 FR-001, FR-005).
import type { Bytes } from "../bytes/bytes.ts";
import type { TaskStore } from "../http/task_store.ts";
import type { Call } from "../lang/calls.ts";
import { nanosOf } from "../net/calls.ts";
import { wholeOf } from "../net/native.ts";
import { numberOfStaples, pemOf, type TlsClientOptions } from "../net/tls.ts";
import { Duration } from "../time/duration.ts";
import {
  answered,
  answeredNow,
  CLOSE,
  CONNECT,
  done,
  doneNow,
  DRAIN,
  FLUSH,
  natsCall,
  NEXT,
  NONE,
  putData,
  receivedFrom,
  REQUEST,
  SUBSCRIBE,
  UNSUBSCRIBE,
} from "./calls.ts";
import { NatsError } from "./errors.ts";
import { JetStream } from "./jetstream.ts";
import { NatsMessage, publish } from "./message.ts";
import { countReceived, observed } from "./observed.ts";
import { NatsTasks } from "./tasks.ts";

interface ConnectOptions {
  name?: string;
  token?: string;
  user?: string;
  password?: string;
  nkey?: string;
  creds?: string;
  tls?: TlsClientOptions;
  reconnect?: boolean;
}

interface SubscribeOptions {
  queue?: string;
  max?: i64;
}

const REQUEST_TIMEOUT: Duration = Duration.seconds(5);

/** Adds who the client is, as `calls.rs` numbers it. */
function putIdentity(call: Call, options: ConnectOptions): void {
  const { token, user, nkey, creds } = options;
  const given = [token, user, nkey, creds].filter((value) => value !== undefined);
  if (given.length > 1) {
    throw new NatsError(
      "`token`, `user`, `nkey` and `creds` do not go together",
      "ERR_NATS_CONFIG",
    );
  }
  if (token !== undefined) {
    call.number(1).text(token).text("");
  } else if (user !== undefined) {
    call.number(2).text(user).text(options.password ?? "");
  } else if (nkey !== undefined) {
    call.number(3).text(nkey).text("");
  } else if (creds !== undefined) {
    call.number(4).text(creds).text("");
  } else {
    call.number(0).text("").text("");
  }
}

function putTls(call: Call, options: TlsClientOptions): void {
  call
    .text(pemOf(options.ca))
    .text(pemOf(options.cert))
    .text(pemOf(options.key))
    .text(pemOf(options.crl))
    .flag(options.minVersion === "1.3")
    .flag(options.insecureSkipVerify ?? false)
    .number(numberOfStaples(options.ocsp ?? "stapled"));
}

/** The messages of a subject, until the program stops the loop or the client ends. */
async function* messages(
  client: i64,
  subject: string,
  { queue, max }: SubscribeOptions,
): AsyncIterable<NatsMessage> {
  const asked = answeredNow(
    natsCall(SUBSCRIBE)
      .number(client)
      .number(max ?? NONE)
      .flag(queue !== undefined)
      .text(subject)
      .text(queue ?? ""),
  );
  const id = asked.numberAt(0);
  asked.end();
  try {
    while (true) {
      const call = await answered(natsCall(NEXT).number(client).number(id));
      const received = call.numberAt(0) === 0 ? null : receivedFrom(call);
      call.end();
      if (received === null) {
        return;
      }
      countReceived();
      yield new NatsMessage(client, received);
    }
  } finally {
    endOf(client, id);
  }
}

/** Ends a subscription. A client that is closed has none. */
function endOf(client: i64, id: i64): void {
  const call = natsCall(UNSUBSCRIBE).number(client).number(id);
  call.now();
  call.end();
}

/**
 * A client, whose connection is of its core.
 * @example
 * ```ts
 * async function told(client: NatsClient): Promise<string | undefined> {
 *   for await (const message of client.subscribe("orders.*")) {
 *     return message.text();
 *   }
 * }
 * ```
 */
export class NatsClient {
  readonly #client: i64;

  constructor(client: i64) {
    this.#client = client;
  }

  publish(
    subject: string,
    data: string | Bytes,
    options: { headers?: Headers; reply?: string } = {},
  ): void {
    publish(this.#client, subject, data, options);
  }

  subscribe(subject: string, options: SubscribeOptions = {}): AsyncIterable<NatsMessage> {
    return messages(this.#client, subject, options);
  }

  async request(
    subject: string,
    data: string | Bytes,
    options: { timeout?: Duration } = {},
  ): Promise<NatsMessage> {
    const wait = nanosOf(options.timeout ?? REQUEST_TIMEOUT);
    return await observed("request", subject, async () => {
      const asked = natsCall(REQUEST).number(this.#client).number(wait).text(subject);
      const call = await answered(putData(asked, data));
      const received = receivedFrom(call);
      call.end();
      return new NatsMessage(this.#client, received);
    });
  }

  /** Waits until the server has read all that was published. */
  async flush(): Promise<void> {
    await done(natsCall(FLUSH).number(this.#client));
  }

  /** Ends the subscriptions, waits until the program reads the messages on their way, and closes the client. */
  async drain(): Promise<void> {
    await done(natsCall(DRAIN).number(this.#client));
  }

  async close(): Promise<void> {
    doneNow(natsCall(CLOSE).number(this.#client));
  }

  async [Symbol.asyncDispose](): Promise<void> {
    await this.close();
  }

  tasks$(name: string): TaskStore {
    return new NatsTasks(this, name);
  }

  jetstream(): JetStream {
    return new JetStream(this.#client);
  }
}

/**
 * Connects to the first server that answers.
 * @example
 * ```ts
 * async function announce(): Promise<void> {
 *   await using client = await nats.connect("nats://localhost:4222");
 *   client.publish("orders.new", "order 7");
 *   await client.flush();
 * }
 * ```
 */
export async function connect(servers: string | string[], options: ConnectOptions = {}): Promise<
  NatsClient
> {
  const urls = typeof servers === "string" ? [servers] : servers;
  const call = natsCall(CONNECT).number(wholeOf(urls.length));
  for (const url of urls) {
    call.text(url);
  }
  call.text(options.name ?? "");
  putIdentity(call, options);
  call.flag(options.reconnect ?? true).flag(options.tls !== undefined);
  putTls(call, options.tls ?? {});
  await answered(call);
  const client = call.numberAt(0);
  call.end();
  return new NatsClient(client);
}
