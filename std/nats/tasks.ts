// The runs of a task in a stream of JetStream, which keeps a message until a process says that its run ended.
import { Bytes } from "../bytes/bytes.ts";
import { LEASE, type TakenRun, type TaskStore } from "../http/task_store.ts";
import { i32 as toI32 } from "../num/convert.ts";
import { Duration } from "../time/duration.ts";
import { crypto } from "../web/crypto.ts";
import type { NatsClient } from "./client.ts";
import type { Consumer } from "./jetstream.ts";
import type { KvBucket } from "./kv.ts";
import type { JsMessage } from "./message.ts";

/** The keys of the runs that wait to start. */
const BUCKET = "rt_task_keys";
/** What a key has before its run is in the stream, with the time in milliseconds, and after. The id of the run follows. */
const ADDING = "adding ";
const ADDED = "added ";
/** After how long a key without its run is that of a process that ended in the middle. */
const FORGOTTEN = 60_000;
/** How long a pull waits for messages. */
const PULL = Duration.seconds(1);
/** The messages that wait for their time count too. */
const PENDING: i64 = 1_000_000;
/** How many milliseconds the clocks of two processes may differ. It is less than a lease. */
const SKEW = 5000;

/** A message of the stream. */
interface Kept {
  data: string;
  /** Its key in the bucket. */
  key?: string;
  /** What tells its run from the others that have had its key. */
  id?: string;
  /** The milliseconds of the clock before which it does not start. */
  due?: number;
}

/** What to do with a delivery of a message: to wait these milliseconds, or to run it as this attempt. */
interface Delivery {
  readonly wait: number;
  readonly attempt: i32;
}

/** What a delivery of a run whose time is `due` is at `now`; `deliveries` counts it. */
export function deliveryOf(due: number | undefined, deliveries: i64, now: number): Delivery {
  if (due === undefined) {
    return { wait: 0, attempt: toI32(deliveries) };
  }
  // The server has waited already for one that comes again, by the clock of the process that had it.
  const left = due - now;
  const wait = left > (deliveries > 1 ? SKEW : 0) ? left : 0;
  // The delivery before its time was no attempt.
  return { wait, attempt: toI32(deliveries > 1 ? deliveries - 1 : 1) };
}

/** Whether the text of a key is of the run `id`. */
export function isOfRun(text: string, id: string | undefined): boolean {
  return id !== undefined && text.endsWith(` ${id}`);
}

export class NatsTasks implements TaskStore {
  readonly #client: NatsClient;
  readonly #name: string;
  // Not their promises: one of a request that ends in the middle would never settle.
  #consumer: Consumer | undefined = undefined;
  #bucket: KvBucket | undefined = undefined;

  constructor(client: NatsClient, name: string) {
    this.#client = client;
    this.#name = name;
  }

  get #subject(): string {
    return `rt.task.${this.#name}`;
  }

  /** The consumer of all the processes. To make it twice changes nothing. */
  async #workers(): Promise<Consumer> {
    if (this.#consumer !== undefined) {
      return this.#consumer;
    }
    const [streams, name] = [this.#client.jetstream(), `RT_TASK_${this.#name}`];
    await streams.addStream({ name, subjects: [this.#subject], retention: "workqueue" });
    const options = { ackWait: LEASE, maxAckPending: PENDING };
    const consumer = await streams.consumer(name, "workers", options);
    this.#consumer = consumer;
    return consumer;
  }

  async #keys(): Promise<KvBucket> {
    const bucket = this.#bucket ?? await this.#client.jetstream().kv(BUCKET);
    this.#bucket = bucket;
    return bucket;
  }

  async add(data: string, delay: Duration, key: string | undefined): Promise<void> {
    await this.#workers();
    const millis = Math.ceil(delay.totalMillis());
    const kept: Kept = millis > 0 ? { data, due: Date.now() + millis } : { data };
    if (key === undefined) {
      await this.#publish(kept);
      return;
    }
    const place = `${this.#name}.${Bytes.from(key).toBase64(true)}`;
    const id = crypto.randomUUID();
    const revision = await this.#claim(place, id);
    if (revision !== null) {
      const keys = await this.#keys();
      try {
        await this.#publish({ ...kept, key: place, id });
        // It changes nothing when the run has already started, which takes the key away.
        await keys.update(place, ADDED + id, revision);
      } catch (error) {
        await keys.delete(place);
        throw error;
      }
    }
  }

  async #publish(kept: Kept): Promise<void> {
    await this.#client.jetstream().publish(this.#subject, JSON.stringify(kept));
  }

  /** Takes the key at `place`, and gives the number of the change; `null` when a run with it waits to start. */
  async #claim(place: string, id: string): Promise<i64 | null> {
    const keys = await this.#keys();
    const own = `${ADDING}${Date.now()} ${id}`;
    const created = await keys.create(place, own);
    if (created !== null) {
      return created;
    }
    const found = await keys.get(place);
    if (found === null) {
      return await keys.create(place, own);
    }
    const text = found.value.toText();
    const [time = ""] = text.slice(ADDING.length).split(" ");
    const isForgotten = text.startsWith(ADDING) && Date.now() - Number(time) > FORGOTTEN;
    return isForgotten ? await keys.update(place, own, found.revision) : null;
  }

  async *take(count: i32): AsyncIterable<TakenRun> {
    const workers = await this.#workers();
    for await (const message of workers.fetch({ max: count, expires: PULL })) {
      const { data, due, key, id } = message.json<Kept>();
      const { wait, attempt } = deliveryOf(due, message.deliveries, Date.now());
      if (wait > 0) {
        message.nak(Duration.millis(wait));
        continue;
      }
      if (key !== undefined) {
        await this.#release(key, id, message.deliveries > 1);
      }
      yield this.#taken(message, data, attempt);
    }
  }

  /** Takes the key away when its run starts. A message that comes again may find there the one of another run. */
  async #release(key: string, id: string | undefined, isAgain: boolean): Promise<void> {
    const keys = await this.#keys();
    if (isAgain) {
      const found = await keys.get(key);
      if (found === null || !isOfRun(found.value.toText(), id)) {
        return;
      }
    }
    await keys.delete(key);
  }

  #taken(message: JsMessage, data: string, attempt: i32): TakenRun {
    const told = async (tell: () => void): Promise<void> => {
      tell();
      await this.#client.flush();
    };
    return {
      data,
      attempt,
      keep: () => told(() => message.working$()),
      end: () => told(() => message.ack()),
      again: (delay) => told(() => message.nak(delay)),
    };
  }
}
