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
  WATCH,
} from "./calls.ts";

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

/** A bucket, which keeps the last value of each key. */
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
