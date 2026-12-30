import { coreCount as coresThere, coreId as thisCore } from "./native.ts";
import { ask } from "./post.ts";
import type { Sendable } from "./sendable.ts";

/** The number of a core, from 0. */
export type CoreId = i32;

/**
 * Every core of the process, in order.
 * @example
 * ```ts
 * console.log(cores().length === coreCount()); // true
 * ```
 */
export function cores(): CoreId[] {
  const all: CoreId[] = [];
  for (let core: i32 = 0; core < coresThere(); core += 1) {
    all.push(core);
  }
  return all;
}

/**
 * The current core.
 * @example
 * ```ts
 * console.log(cores().includes(coreId())); // true
 * ```
 */
export function coreId(): CoreId {
  return thisCore();
}

/**
 * How many cores the process has.
 * @example
 * ```ts
 * console.log(coreCount() >= 1); // true
 * ```
 */
export function coreCount(): i32 {
  return coresThere();
}

/**
 * Runs `f` on `core` and gives its result here. What `f` captures and what it returns are copied.
 * @example
 * ```ts
 * const total = await submitTo(coreId(), () => 2 + 3);
 * console.log(total); // 5
 * ```
 */
export async function submitTo<T extends Sendable>(core: CoreId, f: () => T | Promise<T>): Promise<
  T
> {
  if (core === thisCore()) {
    await undefined;
    return f();
  }
  return ask(core, f);
}

/**
 * Runs `f` on every core and gives the results in the order of the cores.
 * @example
 * ```ts
 * const numbers = await mapCores(() => 1);
 * console.log(numbers.length === coreCount()); // true
 * ```
 */
export async function mapCores<T extends Sendable>(f: () => T | Promise<T>): Promise<T[]> {
  return Promise.all(cores().map((core) => submitTo(core, f)));
}

/** What a core has made for a `local`. */
interface Made<T> {
  readonly value: T;
}

/**
 * A value for each core, which `init` makes the first time that something asks for it there.
 * @example
 * ```ts
 * const cache = local(() => new Map<string, string>());
 * cache().set("name", "Ada");
 * console.log(cache().get("name")); // Ada
 * ```
 */
export function local<T>(init: () => T): () => T {
  let made: Made<T> | undefined = undefined;
  return () => {
    made ??= { value: init() };
    return made.value;
  };
}
