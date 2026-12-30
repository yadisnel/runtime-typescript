import { coreCount as coresThere, coreId as thisCore } from "./native.ts";
import { ask } from "./post.ts";
import type { Sendable } from "./sendable.ts";

/** The number of a core, from 0. */
export type CoreId = i32;

/** Every core of the process, in order. */
export function cores(): CoreId[] {
  const all: CoreId[] = [];
  for (let core: i32 = 0; core < coresThere(); core += 1) {
    all.push(core);
  }
  return all;
}

/** The current core. */
export function coreId(): CoreId {
  return thisCore();
}

/** How many cores the process has. */
export function coreCount(): i32 {
  return coresThere();
}

/** Runs `f` on `core` and gives its result here. What `f` captures and what it returns are copied. */
export async function submitTo<T extends Sendable>(core: CoreId, f: () => T | Promise<T>): Promise<
  T
> {
  if (core === thisCore()) {
    await undefined;
    return f();
  }
  return ask(core, f);
}

/** Runs `f` on every core and gives the results in the order of the cores. */
export async function mapCores<T extends Sendable>(f: () => T | Promise<T>): Promise<T[]> {
  return Promise.all(cores().map((core) => submitTo(core, f)));
}

/** What a core has made for a `local`. */
interface Made<T> {
  readonly value: T;
}

/** A value for each core, which `init` makes the first time that something asks for it there. */
export function local<T>(init: () => T): () => T {
  let made: Made<T> | undefined = undefined;
  return () => {
    made ??= { value: init() };
    return made.value;
  };
}
