// `JetStream`, its streams and its consumers (037 FR-001, FR-005).
import type { Bytes } from "../bytes/bytes.ts";
import type { Call } from "../lang/calls.ts";
import { nanosOf, whole } from "../net/calls.ts";
import { wholeOf } from "../net/native.ts";
import { Duration } from "../time/duration.ts";
import { carried } from "../trace/span.ts";
import {
  ADD_CONSUMER,
  ADD_STREAM,
  answered,
  answeredNow,
  done,
  END_LOOP,
  LOOP,
  natsCall,
  NONE,
  numberAfter,
  PULL,
  putData,
  putHeaders,
  receivedFrom,
  STORE,
} from "./calls.ts";
import { NatsError } from "./errors.ts";
import { type KvBucket, openBucket } from "./kv.ts";
import { JsMessage } from "./message.ts";
import { observed } from "./observed.ts";

/** A stream. A limit that is not given does not exist. */
export interface StreamConfig {
  name: string;
  subjects: string[];
  /** What a message waits for before it goes: a limit, every consumer, or one of them. */
  retention?: "limits" | "interest" | "workqueue";
  storage?: "file" | "memory";
  maxMessages?: i64;
  maxBytes?: i64;
  maxAge?: Duration;
  replicas?: i32;
  /** How long the stream knows the `msgId` of a message. */
  duplicateWindow?: Duration;
}

/** What a JetStream stream has. */
export interface StreamInfo {
  name: string;
  messages: i64;
  bytes: i64;
  firstSeq: i64;
  lastSeq: i64;
  consumers: i64;
}

/** Which messages of a stream a consumer gets, and how it acknowledges them. */
export interface ConsumerConfig {
  filterSubject?: string;
  /** The first message: that of the stream, its last one, or the next one that comes. */
  deliver?: "all" | "last" | "new";
  /** How long the server waits for an acknowledgement before it sends the message again. */
  ackWait?: Duration;
  maxDeliver?: i64;
  maxAckPending?: i64;
}

const FETCH: i32 = 100;
const FETCH_EXPIRES: Duration = Duration.seconds(5);

function numberOfRetention(retention: "limits" | "interest" | "workqueue"): i64 {
  switch (retention) {
    case "limits":
      return 0;
    case "interest":
      return 1;
    case "workqueue":
      return 2;
  }
}

function numberOfDelivery(deliver: "all" | "last" | "new"): i64 {
  switch (deliver) {
    case "all":
      return 0;
    case "last":
      return 1;
    case "new":
      return 2;
  }
}

/** The messages of a loop over a consumer, which ends with the loop of the program. */
async function* messages(client: i64, started: Call): AsyncIterable<JsMessage> {
  const asked = answeredNow(started);
  const id = asked.numberAt(0);
  asked.end();
  try {
    while (true) {
      const call = await answered(natsCall(PULL).number(client).number(id));
      const message = call.numberAt(0) === 0 ? null : messageOf(client, call);
      call.end();
      if (message === null) {
        return;
      }
      yield message;
    }
  } finally {
    endLoop(client, id);
  }
}

function messageOf(client: i64, call: Call): JsMessage {
  const received = receivedFrom(call);
  return new JsMessage(client, received, {
    deliveries: numberAfter(call, 0),
    seq: numberAfter(call, 1),
  });
}

function endLoop(client: i64, id: i64): void {
  const call = natsCall(END_LOOP).number(client).number(id);
  call.now();
  call.end();
}

/**
 * A consumer, which gives the messages of a stream that the program asks for.
 * @example
 * ```ts
 * async function work(consumer: Consumer): Promise<void> {
 *   for await (const message of consumer.fetch({ max: 10 })) {
 *     console.log(message.text());
 *     message.ack();
 *   }
 * }
 * ```
 */
export class Consumer {
  readonly #client: i64;
  readonly #stream: string;
  readonly name: string;

  constructor(client: i64, stream: string, name: string) {
    this.#client = client;
    this.#stream = stream;
    this.name = name;
  }

  #loop(most: i64, wait: i64): AsyncIterable<JsMessage> {
    const call = natsCall(LOOP).number(this.#client).number(most).number(wait);
    return messages(this.#client, call.text(this.#stream).text(this.name));
  }

  /** The messages that there are or that come before `expires`, up to `max`. */
  fetch(options: { max?: i32; expires?: Duration } = {}): AsyncIterable<JsMessage> {
    const { max = FETCH, expires = FETCH_EXPIRES } = options;
    if (max < 1) {
      throw new NatsError("`max` starts at 1", "ERR_NATS_CONFIG");
    }
    return this.#loop(whole(max), nanosOf(expires));
  }

  /** The messages that there are and those that come, until the program stops the loop. */
  consume(): AsyncIterable<JsMessage> {
    return this.#loop(NONE, 0);
  }
}

/**
 * The streams of the servers.
 * @example
 * ```ts
 * async function store(streams: JetStream): Promise<i64> {
 *   await streams.addStream({ name: "ORDERS", subjects: ["orders.*"] });
 *   const { seq } = await streams.publish("orders.new", "order 7", { msgId: "7" });
 *   return seq;
 * }
 * ```
 */
export class JetStream {
  readonly #client: i64;

  constructor(client: i64) {
    this.#client = client;
  }

  /** Publishes a message, and waits until a stream has it. */
  async publish(
    subject: string,
    data: string | Bytes,
    options: { msgId?: string; expect?: { lastSequence?: i64 } } = {},
  ): Promise<{ stream: string; seq: i64; duplicate: boolean }> {
    const headers = new Headers();
    if (options.msgId !== undefined) {
      headers.append("Nats-Msg-Id", options.msgId);
    }
    if (options.expect?.lastSequence !== undefined) {
      headers.append("Nats-Expected-Last-Sequence", String(options.expect.lastSequence));
    }
    return await observed("store", subject, async () => {
      for (const [name, value] of carried()) {
        headers.append(name, value);
      }
      const asked = natsCall(STORE).number(this.#client).text(subject);
      const call = await answered(putData(putHeaders(asked, headers), data));
      const stored = {
        stream: call.textAt(0),
        seq: call.numberAt(0),
        duplicate: call.numberAt(1) !== 0,
      };
      call.end();
      return stored;
    });
  }

  /** Makes a stream. One that is there with the same configuration stays as it is. */
  async addStream(config: StreamConfig): Promise<StreamInfo> {
    const asked = natsCall(ADD_STREAM)
      .number(this.#client)
      .text(config.name)
      .number(wholeOf(config.subjects.length));
    for (const subject of config.subjects) {
      asked.text(subject);
    }
    asked
      .number(numberOfRetention(config.retention ?? "limits"))
      .flag(config.storage === "memory")
      .number(config.maxMessages ?? NONE)
      .number(config.maxBytes ?? NONE)
      .number(nanosOf(config.maxAge))
      .number(config.replicas === undefined ? NONE : whole(config.replicas))
      .number(nanosOf(config.duplicateWindow));
    const call = await answered(asked);
    const info: StreamInfo = {
      name: config.name,
      messages: call.numberAt(0),
      bytes: call.numberAt(1),
      firstSeq: call.numberAt(2),
      lastSeq: call.numberAt(3),
      consumers: call.numberAt(4),
    };
    call.end();
    return info;
  }

  /** The consumer with a name, which is made when it is not there. `config` makes it or changes it. */
  async consumer(stream: string, name: string, config?: ConsumerConfig): Promise<Consumer> {
    const call = natsCall(ADD_CONSUMER)
      .number(this.#client)
      .text(stream)
      .text(name)
      .flag(config !== undefined);
    if (config !== undefined) {
      call.flag(config.filterSubject !== undefined);
      if (config.filterSubject !== undefined) {
        call.text(config.filterSubject);
      }
      call
        .number(numberOfDelivery(config.deliver ?? "all"))
        .number(nanosOf(config.ackWait))
        .number(config.maxDeliver ?? NONE)
        .number(config.maxAckPending ?? NONE);
    }
    await done(call);
    return new Consumer(this.#client, stream, name);
  }

  /** A bucket of keys and values, which is made when it is not there. */
  async kv(bucket: string): Promise<KvBucket> {
    return await openBucket(this.#client, bucket);
  }
}
