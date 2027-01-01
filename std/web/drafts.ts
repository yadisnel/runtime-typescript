// The requests of an editor who sees what is not published. `rt:cache` puts its function here when the
// program uses it.
import type { Ctx } from "./context.ts";

/** What was made of cached results: their tags, and the nanoseconds after which it is made again and ends. */
export interface Gathered<T> {
  readonly value: T;
  readonly tags: readonly string[];
  readonly revalidate: i64;
  readonly expire: i64;
  /** Whether one of the tags changed meanwhile. */
  readonly isOld: boolean;
}

/** What some tags make old. */
export interface Tagged {
  readonly tags: ReadonlySet<string>;
  /** It is made again when somebody asks for it, and nobody gets it after `last`. */
  age(now: i64, last: i64): void;
}

/** What `rt:cache` knows of the pieces of a page; nothing in a program without cached results. */
interface Pieces {
  gather: ((make: () => Promise<Response>) => Promise<Gathered<Response>>) | undefined;
  watch: ((one: Tagged) => void) | undefined;
  leave: ((one: Tagged) => void) | undefined;
  /** The time after which nobody gets what has `tags`, by the changes that this core has heard of. */
  lastOf: ((tags: ReadonlySet<string>) => i64) | undefined;
  /** The next step of the core, and whether what began at one is old for the path of the request that runs. */
  step: (() => i64) | undefined;
  isBefore: ((begun: i64) => boolean) | undefined;
}

export const pieces: Pieces = {
  gather: undefined,
  watch: undefined,
  leave: undefined,
  lastOf: undefined,
  step: undefined,
  isBefore: undefined,
};

interface Drafts {
  /**
   * Turns the caches off for the code that runs when the request is in draft mode, and gives what turns them on again. As in
   * `traced.ts`, it does not take the code as a function.
   */
  begin: ((ctx: Ctx) => (() => void) | undefined) | undefined;
  /** Whether the running code answers a request in draft mode. */
  isOn: (() => boolean) | undefined;
  /** Whether the running code makes a page for no request. */
  isStill: (() => boolean) | undefined;
  /** What stands for the nonce of a page in what the build makes, which has to be the same in each build. */
  mark: string | undefined;
}

export const drafts: Drafts = {
  begin: undefined,
  isOn: undefined,
  isStill: undefined,
  mark: undefined,
};
