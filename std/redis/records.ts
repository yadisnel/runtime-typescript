// The sessions and the magic links that wait in Redis or Valkey.
import type { RecordStore } from "../auth/records.ts";
import type { Duration } from "../time/duration.ts";
import type { Redis, RedisScript } from "./client.ts";
import { textOrNull } from "./replies.ts";

/** Gives a record and takes it out in one step, also in the servers without `GETDEL`. */
const TAKE = `
local record = redis.call('get', KEYS[1])
if record then redis.call('del', KEYS[1]) end
return record`;

export class RedisRecords implements RecordStore {
  readonly #client: Redis;
  readonly #prefix: string;
  readonly #take: RedisScript;

  constructor(client: Redis, use: string) {
    this.#client = client;
    this.#prefix = `rt:${use}:`;
    this.#take = client.script(TAKE);
  }

  async load(name: string): Promise<string | null> {
    return await this.#client.get(this.#prefix + name);
  }

  async save(name: string, record: string, ttl: Duration): Promise<void> {
    await this.#client.set(this.#prefix + name, record, { ex: ttl });
  }

  async renew(name: string, record: string, ttl: Duration): Promise<boolean> {
    return await this.#client.set(this.#prefix + name, record, { ex: ttl, xx: true }) !== null;
  }

  async remove(name: string): Promise<void> {
    await this.#client.del(this.#prefix + name);
  }

  async take(name: string): Promise<string | null> {
    return textOrNull(await this.#take.run([this.#prefix + name], []));
  }
}
