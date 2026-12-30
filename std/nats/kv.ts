// The buckets of keys and values of `JetStream` (037 FR-001, FR-005).
import type { Bytes } from "../bytes/bytes.ts";
import {
  answered,
  BUCKET,
  CHANGE,
  dataAt,
  done,
  END_LOOP,
  GET,
  natsCall,
  PUT,
  putData,
  REPLACE,
  WATCH,
} from "./calls.ts";

/** For `REPLACE`: the key has no value. */
const ANY_ABSENCE: i64 = -1;

/** A change of a key. */
export interface KvEntry {
  key: string;
  /** The value, or `null` when the key was deleted. */
  value: Bytes | null;
  revision: i64;
}

async function* changes(client: i64, bucket: string, key: string | undefined): AsyncIterable<
  KvEntry
> {
  const asked = natsCall(WATCH).number(client).flag(key !== undefined).text(bucket);
  await answered(key === undefined ? asked : asked.text(key));
  const id = asked.numberAt(0);
  asked.end();
  try {
    while (true) {
      const call = await answered(natsCall(CHANGE).number(client).number(id));
      const entry: KvEntry | null = call.numberAt(0) === 0
        ? null
        : {
            key: call.textAt(0),
            value: call.numberAt(3) === 0 ? null : dataAt(call, 1),
            revision: call.numberAt(2),
          };
      call.end();
      if (entry === null) {
        return;
      }
      yield entry;
    }
  } finally {
    const end = natsCall(END_LOOP).number(client).number(id);
    end.now();
    end.end();
  }
}

/**
 * A bucket, which keeps the last value of each key.
 * @example
 * ```ts
 * async function theme(client: NatsClient): Promise<string | undefined> {
 *   const settings = await client.jetstream().kv("settings");
 *   await settings.put("theme", "dark");
 *   return (await settings.get("theme"))?.value.toText();
 * }
 * ```
 */
export class KvBucket {
  readonly #client: i64;
  readonly name: string;

  constructor(client: i64, name: string) {
    this.#client = client;
    this.name = name;
  }

  async get(key: string): Promise<{ value: Bytes; revision: i64 } | null> {
    const call = await answered(natsCall(GET).number(this.#client).text(this.name).text(key));
    const found = call.numberAt(0) === 0
      ? null
      : { value: dataAt(call, 1), revision: call.numberAt(2) };
    call.end();
    return found;
  }

  /** Writes a value and gives the number of the change. */
  async put(key: string, value: string | Bytes): Promise<i64> {
    const asked = natsCall(PUT).number(this.#client).flag(true).text(this.name).text(key);
    const call = await answered(putData(asked, value));
    const revision = call.numberAt(0);
    call.end();
    return revision;
  }

  /** Writes a value if the key has none, and gives the number of the change; `null` when it has one. */
  async create(key: string, value: string | Bytes): Promise<i64 | null> {
    return await this.#written(key, value, ANY_ABSENCE);
  }

  /** Writes a value if the last change of the key is `revision`; `null` when it is another one. */
  async update(key: string, value: string | Bytes, revision: i64): Promise<i64 | null> {
    return await this.#written(key, value, revision);
  }

  async #written(key: string, value: string | Bytes, revision: i64): Promise<i64 | null> {
    const asked = natsCall(REPLACE).number(this.#client).number(revision).text(this.name).text(key);
    const call = await answered(putData(asked, value));
    const written = call.numberAt(0) === 0 ? null : call.numberAt(1);
    call.end();
    return written;
  }

  async delete(key: string): Promise<void> {
    await done(natsCall(PUT).number(this.#client).flag(false).text(this.name).text(key));
  }

  /** The last value of each key and the changes that come, of all the keys or of those that fit `key`. */
  watch(key?: string): AsyncIterable<KvEntry> {
    return changes(this.#client, this.name, key);
  }
}

export async function openBucket(client: i64, name: string): Promise<KvBucket> {
  await done(natsCall(BUCKET).number(client).text(name));
  return new KvBucket(client, name);
}
