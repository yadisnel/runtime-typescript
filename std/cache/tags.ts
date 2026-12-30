// The tags of the cached results (066 FR-003, FR-004): each core has its results by their tags, and a tag that changes goes
// to every core.
import { mapCores } from "../core/smp.ts";
import { TaskLocal } from "../core/task_local.ts";
import { error as report } from "../lang/console.ts";
import { monotonicNanos } from "../time/clock.ts";
import { invalidations } from "./figures.ts";
import { type CacheLife, lifeOf, NEVER } from "./life.ts";
import { changePath, changePaths, type PathKind, pathOf } from "./paths.ts";

/** A result that some tags make old. */
export interface Tagged {
  readonly tags: ReadonlySet<string>;
  /** It is made again when somebody asks for it, and nobody gets it after `last`. */
  age(now: i64, last: i64): void;
}

/** A result that is being made. */
export class Making {
  /** The tags of its function, those that it adds, and those of the results that it takes. */
  readonly tags: Set<string>;
  /** The tags that have changed since it began. */
  readonly changed = new Set<string>();

  constructor(tags: readonly string[]) {
    this.tags = new Set(tags);
  }

  /** Whether what it read may be old. */
  get isOld(): boolean {
    return [...this.changed].some((tag) => this.tags.has(tag));
  }
}

/** What is before a path and its kind where it goes as a tag to the other cores and processes. */
const PAGE = "rt:page ";
const LAYOUT = "rt:layout ";

const making = new TaskLocal<Making>();
const running = new Set<Making>();
const byTag = new Map<string, Set<Tagged>>();
/** Whether the running code is a server action, whose client has to see what it changes. */
export const inAction = new TaskLocal<boolean>();

/** Runs `make`, whose result is `own`. */
export async function made<R>(own: Making, make: () => Promise<R>): Promise<R> {
  running.add(own);
  try {
    return await making.run(own, make);
  } finally {
    running.delete(own);
  }
}

/** Gives `tags` to the result that takes another one with them. */
export function pass(tags: ReadonlySet<string>): void {
  const own = making.value;
  for (const tag of own === undefined ? [] : tags) {
    own?.tags.add(tag);
  }
}

export function index(one: Tagged): void {
  for (const tag of one.tags) {
    const same = byTag.get(tag);
    if (same === undefined) {
      byTag.set(tag, new Set([one]));
    } else {
      same.add(one);
    }
  }
}

export function unindex(one: Tagged): void {
  for (const tag of one.tags) {
    const same = byTag.get(tag);
    if (same?.delete(one) === true && same.size === 0) {
      byTag.delete(tag);
    }
  }
}

/** Whether `tag` is a path that `revalidatePath` was given. */
export function isPath(tag: string): boolean {
  return tag.startsWith(PAGE) || tag.startsWith(LAYOUT);
}

/** Makes the results with `tag` of this core old. They are given for `window` nanoseconds more at most. */
export function change(tag: string, window: i64): void {
  if (isPath(tag)) {
    const kind = tag.startsWith(PAGE) ? "page" : "layout";
    changePath(tag.slice((kind === "page" ? PAGE : LAYOUT).length), kind);
    return;
  }
  const now = monotonicNanos();
  const last = window === NEVER ? NEVER : now + window;
  const same = [...byTag.get(tag) ?? []];
  for (const one of same) {
    one.age(now, last);
    invalidations.inc();
  }
  for (const one of running) {
    one.changed.add(tag);
  }
}

/** Makes all the results with a tag old, for one that nobody told this core of. */
export function changeAll(): void {
  for (const tag of [...byTag.keys()]) {
    change(tag, NEVER);
  }
  changePaths();
}

/** Who else hears of a tag that changes: the other processes and the CDN. */
export const elsewhere: ((tag: string, window: i64) => Promise<void>)[] = [];

/** One that cannot be told goes to the log: what the program wrote is written, and it is not to be done again. */
async function told(
  tell: (tag: string, window: i64) => Promise<void>,
  tag: string,
  window: i64,
): Promise<void> {
  try {
    await tell(tag, window);
  } catch (error) {
    report(error);
  }
}

async function changeEverywhere(tag: string, window: i64): Promise<void> {
  await mapCores(() => change(tag, window));
  await Promise.all(elsewhere.map((tell) => told(tell, tag, window)));
}

function outside(code: string, message: string): Error {
  const error = new Error(message);
  error.code = code;
  return error;
}

/**
 * Adds tags to the result that the running cached function is making.
 * @example
 * ```ts
 * const profile = cached(async (id: number) => {
 *   cacheTag(`user-${id}`);
 *   return { id, name: "Ada" };
 * });
 * const user = await profile(1);
 * console.log(user.id); // 1
 * ```
 */
export function cacheTag(...tags: string[]): void {
  const own = making.value;
  if (own === undefined) {
    throw outside("ERR_CACHE_TAG_CONTEXT", "`cacheTag` is for the code of a cached function");
  }
  for (const tag of tags) {
    own.tags.add(tag);
  }
}

/**
 * Makes the results with `tag` old on every core: the next read gets the old one, and a new one is made meanwhile.
 * @example
 * ```ts
 * await revalidateTag("users");
 * ```
 */
export async function revalidateTag(tag: string, profile?: CacheLife): Promise<void> {
  await changeEverywhere(tag, profile === undefined ? NEVER : lifeOf(profile).expire);
}

/**
 * Makes the results of every core old for the requests of `path` that begin after it.
 * @example
 * ```ts
 * await revalidatePath("/blog/:slug");
 * await revalidatePath("/blog", "layout");
 * ```
 */
export async function revalidatePath(path: string, kind: PathKind = "page"): Promise<void> {
  await changeEverywhere(`${kind === "page" ? PAGE : LAYOUT}${pathOf(path)}`, 0);
}

/**
 * Takes out the results with `tag` on every core, so that the next read waits for a new one.
 * @example
 * ```ts
 * await updateTag("users");
 * ```
 */
export async function updateTag(tag: string): Promise<void> {
  if (inAction.value !== true) {
    throw outside("ERR_UPDATE_TAG_CONTEXT", "`updateTag` is for the code of a server action");
  }
  await changeEverywhere(tag, 0);
}
