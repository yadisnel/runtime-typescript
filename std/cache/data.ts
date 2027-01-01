// `cached`: the results of a function by its arguments, in the heap of the core.
import { asCore, shared } from "../core/as_core.ts";
import type { Sendable } from "../core/sendable.ts";
import { error as report } from "../lang/console.ts";
import { i64 } from "../num/convert.ts";
import { monotonicNanos, nanosAfter } from "../time/clock.ts";
import { drafts, type Tagged } from "../web/drafts.ts";
import { noRequest } from "../web/no_request.ts";
import { isDrafting } from "./draft.ts";
import { countRead, refreshes } from "./figures.ts";
import { type CacheLife, type Life, lifeOf, shorter } from "./life.ts";
import { detached, programSetting, valueKey, valueSize } from "./native.ts";
import { isBefore, ofPath, step } from "./paths.ts";
import { type Kept, Room } from "./room.ts";
import { index, isMaking, made, Making, pass, unindex } from "./tags.ts";

/** What a cached function may give: what can be copied, as each reader gets a copy of its own. */
export type Serializable = Sendable;

/** `[cache] max_bytes` when `rt.toml` does not say it: 256 MiB. */
const MAX_BYTES: i64 = 268_435_456;
/** How many times a result is made when its tags change meanwhile. The last one is given and not kept. */
const ATTEMPTS = 3;

const written = programSetting("cache.max_bytes");
const room = new Room(written === "" ? MAX_BYTES : i64.parse(written));

/** What makes a result, and the tags that it has from the start. */
interface Source<R> {
  readonly make: () => Promise<R>;
  readonly tags: () => readonly string[];
}

interface Result<R> {
  readonly value: R;
  readonly tags: ReadonlySet<string>;
  readonly life: Life;
}

class Entry<R> implements Kept, Tagged {
  readonly value: R;
  readonly tags: ReadonlySet<string>;
  readonly life: Life;
  readonly bytes: i64;
  /** The step of the core at which it began to be made. */
  readonly begun: i64;
  /** The time of the clock from which it is made again, and the one from which nobody gets it. */
  old: i64;
  last: i64;
  readonly #forget: (entry: Entry<R>) => void;

  constructor(
    { value, tags, life }: Result<R>,
    bytes: i64,
    [begun, old, last]: [i64, i64, i64],
    forget: (entry: Entry<R>) => void,
  ) {
    this.value = value;
    this.tags = tags;
    this.life = life;
    this.bytes = bytes;
    this.begun = begun;
    this.old = old;
    this.last = last;
    this.#forget = forget;
  }

  age(now: i64, last: i64): void {
    this.old = now < this.old ? now : this.old;
    this.last = last < this.last ? last : this.last;
  }

  drop(): void {
    this.#forget(this);
  }
}

/** A result that is being made, and the step of the core at which it began. */
interface Pending<R> {
  readonly begun: i64;
  readonly result: Promise<Result<R>>;
}

/** Waits for a result that is made while the old one is given. One that fails leaves the old one until it expires. */
async function reported(making: Promise<unknown>): Promise<void> {
  try {
    await making;
  } catch (error) {
    report(error);
  }
}

/** The results of one function. */
class Results<R> {
  /** What the function says, if it says it. */
  readonly #life: Life | undefined;
  readonly #entries = new Map<string, Entry<R>>();
  /** The results that are being made, which all who ask for them wait for. */
  readonly #making = new Map<string, Pending<R>>();

  constructor(life: Life | undefined) {
    this.#life = life;
  }

  async read(key: string, source: Source<R>): Promise<R> {
    const entry = this.#entries.get(key);
    const now = monotonicNanos();
    if (entry === undefined || now >= entry.last || isBefore(entry.begun)) {
      countRead("miss");
      return this.#taken(await this.#made(key, source));
    }
    room.touch(entry);
    const isOld = now >= entry.old;
    countRead(isOld ? "stale" : "hit");
    if (isOld && !this.#making.has(key)) {
      refreshes.inc();
      const making = this.#made(key, source);
      asCore(() => detached(reported(making)));
    }
    return this.#taken(isOld && isMaking() ? await this.#newer(key, entry) : entry);
  }

  /** A copy of a result for one reader, whose own result has its tags and its times. */
  #taken({ value, tags, life }: Result<R>): R {
    pass(tags, life);
    return structuredClone(value);
  }

  /** The result that is being made in the place of `entry`, or `entry` when it fails: whoever makes another keeps it. */
  async #newer(key: string, entry: Entry<R>): Promise<Result<R>> {
    try {
      return await this.#making.get(key)?.result ?? entry;
    } catch {
      // The refresh has written the error in the log.
      return entry;
    }
  }

  /** The result that is being made, or a new one. */
  #made(key: string, source: Source<R>): Promise<Result<R>> {
    const before = this.#making.get(key);
    if (before !== undefined && !isBefore(before.begun)) {
      return before.result;
    }
    const begun = step();
    const result = shared(ofPath(() => this.#make(key, source, begun)));
    this.#making.set(key, { begun, result });
    return result;
  }

  async #make(key: string, { make, tags }: Source<R>, begun: i64): Promise<Result<R>> {
    try {
      let left = ATTEMPTS;
      while (true) {
        const own = new Making(tags());
        const since = monotonicNanos();
        const value = await made(own, make);
        // One that says nothing of its life is no older than the results that it is made of may be.
        const life = this.#life ?? shorter(lifeOf(undefined), own.life);
        const result = { value, tags: own.tags, life };
        left -= 1;
        if (!own.isOld) {
          this.#keep(key, result, [begun, since]);
          return result;
        }
        if (left === 0) {
          return result;
        }
      }
    } finally {
      // Another one may have begun after a change.
      if (this.#making.get(key)?.begun === begun) {
        this.#making.delete(key);
      }
    }
  }

  #keep(key: string, result: Result<R>, [begun, since]: [i64, i64]): void {
    const before = this.#entries.get(key);
    if (before !== undefined) {
      if (before.begun > begun) {
        // It began after this one, which may have read what was there before a change.
        return;
      }
      room.remove(before);
      this.#forget(key, before);
    }
    const { revalidate, expire } = result.life;
    const bytes = valueSize([result.value]) + valueSize([key]);
    const times: [i64, i64, i64] = [
      begun,
      nanosAfter(since, revalidate),
      nanosAfter(since, expire),
    ];
    const entry = new Entry(result, bytes, times, (dropped) => this.#forget(key, dropped));
    if (room.add(entry)) {
      this.#entries.set(key, entry);
      index(entry);
    }
  }

  #forget(key: string, entry: Entry<R>): void {
    if (this.#entries.get(key) === entry) {
      this.#entries.delete(key);
      unindex(entry);
    }
  }
}

/** How long the results of a function are kept, their tags and their keys. */
export interface CachedOptions<A extends Sendable[]> {
  life?: CacheLife;
  /** The tags of the results, which `revalidateTag` and `updateTag` make old. */
  tags?: string[] | ((...args: A) => string[]);
  /** What tells a call from another: its arguments by default. */
  key?: (...args: A) => string;
}

/**
 * A function that keeps the results of `f` by its arguments. Calls at the same time share one result.
 * @example
 * ```ts
 * const profile = cached(async (id: number) => ({ id, name: "Ada" }), { tags: ["users"] });
 * const user = await profile(1);
 * console.log(user.name); // Ada
 * ```
 */
export function cached<A extends Sendable[], R extends Serializable>(
  f: (...args: A) => Promise<R> | R,
  options: CachedOptions<A> = {},
): (...args: A) => Promise<R> {
  const { key, life, tags = [] } = options;
  const results = new Results<R>(life === undefined ? undefined : lifeOf(life));
  return async (...args) => {
    const source = {
      make: async () => await f(...args),
      tags: () => typeof tags === "function" ? tags(...args) : tags,
    };
    // An editor gets what is there now, and nobody else gets what the editor sees.
    return isDrafting()
      ? await made(new Making(source.tags()), source.make)
      : await results.read(key === undefined ? valueKey([args]) : key(...args), source);
  };
}

/**
 * Says that the code after it is of one request. The compiler refuses it in a cached function.
 * @example
 * ```ts
 * async function visits(): Promise<number> {
 *   await connection();
 *   return Math.random();
 * }
 * ```
 */
export async function connection(): Promise<void> {
  if (drafts.isStill?.() === true) {
    throw noRequest("connection()");
  }
}
