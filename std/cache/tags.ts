// The tags of the cached results: each core has its results by their tags, and a tag that changes goes
// to every core.
import { mapCores } from "../core/smp.ts";
import { TaskLocal } from "../core/task_local.ts";
import { error as report } from "../lang/console.ts";
import { monotonicNanos } from "../time/clock.ts";
import { pieces, type Tagged } from "../web/drafts.ts";
import { invalidations } from "./figures.ts";
import { type CacheLife, type Life, lifeOf, NEVER, shorter } from "./life.ts";
import { changePath, changePaths, isBefore, type PathKind, pathOf, step } from "./paths.ts";

/** The tags whose change a core remembers, for the pages of the build that it has not served yet. */
const MOST = 10_000;

/** A result that is being made. */
export class Making {
  /** The tags of its function, those that it adds, and those of the results that it takes. */
  readonly tags: Set<string>;
  /** The tags that have changed since it began. */
  readonly changed = new Set<string>();
  /** The shortest times of the results that it takes. */
  life: Life = { stale: NEVER, revalidate: NEVER, expire: NEVER };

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

/** Whether the running code makes a result, which is kept with all that it takes. */
export function isMaking(): boolean {
  return making.value !== undefined;
}

/** Gives the tags and the times of a result to the one that takes it. */
export function pass(tags: ReadonlySet<string>, life: Life): void {
  const own = making.value;
  if (own === undefined) {
    return;
  }
  for (const tag of tags) {
    own.tags.add(tag);
  }
  own.life = shorter(own.life, life);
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

/** The time after which nobody gets what had each tag when it changed; for every tag with more than `MOST`. */
const lasts = new Map<string, i64>();
let lastOfAll = NEVER;

function remember(tag: string, last: i64): void {
  const known = lasts.get(tag);
  lasts.set(tag, known !== undefined && known < last ? known : last);
  if (lasts.size > MOST) {
    lasts.clear();
    lastOfAll = monotonicNanos();
  }
}

function lastOf(tags: ReadonlySet<string>): i64 {
  let last = tags.size === 0 ? NEVER : lastOfAll;
  for (const tag of tags) {
    const one = lasts.get(tag) ?? NEVER;
    last = one < last ? one : last;
  }
  return last;
}

// The pages with a copy in the core are made of cached results too.
pieces.gather = async (make) => {
  const own = new Making([]);
  const value = await made(own, make);
  const { life: { revalidate, expire }, isOld } = own;
  return { value, tags: [...own.tags], revalidate, expire, isOld };
};
pieces.watch = index;
pieces.leave = unindex;
pieces.lastOf = lastOf;
pieces.step = step;
pieces.isBefore = isBefore;

/** Makes the results with `tag` of this core old. They are given for `window` nanoseconds more at most. */
export function change(tag: string, window: i64): void {
  if (isPath(tag)) {
    const kind = tag.startsWith(PAGE) ? "page" : "layout";
    changePath(tag.slice((kind === "page" ? PAGE : LAYOUT).length), kind);
    return;
  }
  const now = monotonicNanos();
  const last = window === NEVER ? NEVER : now + window;
  remember(tag, last);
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
 * await revalidatePath("/blog/first");
 * await revalidatePath("/blog/[slug]");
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
 * // What an action calls once it has changed a user.
 * async function changed(id: i32): Promise<void> {
 *   await updateTag(`user-${id}`);
 *   await updateTag("users");
 * }
 * ```
 */
export async function updateTag(tag: string): Promise<void> {
  if (inAction.value !== true) {
    throw outside("ERR_UPDATE_TAG_CONTEXT", "`updateTag` is for the code of a server action");
  }
  await changeEverywhere(tag, 0);
}
