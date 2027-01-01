// The members of `Promise` (`contracts/language/api-promise.md`). The rules for the names are those of `array.ts`; the
// constructor is the member `new`.
//
// Each function waits for as many microtasks as the steps of ECMAScript take, so the callbacks run in the same order.

import { from$1 } from "./array.ts";
import {
  adoptPromise,
  detached,
  elementAt,
  fulfilPromise,
  followersOf,
  forward,
  listOf,
  pendingPromise,
  promiseOf,
  rejectPromise,
  retyped,
  valuesOf,
} from "./native.ts";

const CYCLE = "Chaining cycle detected for promise #<Promise>";

/** The two functions that settle a promise; only the first call of either does anything. */
interface Resolvers<T> {
  promise: Promise<T>;
  resolve: (value: T | PromiseLike<T>) => void;
  reject: (reason?: unknown) => void;
}

/** Rejects `made` with `reason`, or with the error of throwing it when it is no `Error`. */
function refuse<T>(made: Promise<T>, reason: unknown): void {
  try {
    throw reason;
  } catch (error) {
    rejectPromise(made, error);
  }
}

/** Settles `made` as `value`, a promise, is settled. ECMAScript calls its `then` in a microtask of its own. */
async function follow<T>(made: Promise<T>, value: Promise<T>): Promise<void> {
  await undefined;
  try {
    fulfilPromise(made, retyped(await value));
  } catch (error) {
    rejectPromise(made, error);
  }
}

function settle<T>(made: Promise<T>, value: T | PromiseLike<T>): void {
  const followed = promiseOf<T | PromiseLike<T>, T>(value);
  if (!followed) {
    fulfilPromise(made, retyped(value));
    return;
  }
  if (followed === made) {
    rejectPromise(made, new TypeError(CYCLE));
    return;
  }
  if (!forward(made, followed)) {
    detached(follow(made, followed));
  }
}

/** Something that is settled at the same time as the promise that stands for an object with a `then`. */
interface Follower {
  resolve: (value: unknown) => void;
  reject: (reason: unknown) => void;
}

/** The `then` of an object of the program, with the object as its `this`. */
type Then = (resolve: (value: unknown) => void, reject: (reason: unknown) => void) => void;

/** Rejects `made`, which stands for an object with a `then`, and what follows it. */
function refuseAll(made: Promise<unknown>, followers: readonly Follower[], reason: unknown): void {
  try {
    throw reason;
  } catch (error) {
    rejectPromise(made, error);
    for (const follower of followers) {
      follower.reject(error);
    }
  }
}

/** Settles `made`, which stands for an object with a `then`, and what follows it, with what its `then` gives. */
function settleAll(made: Promise<unknown>, followers: readonly Follower[], value: unknown): void {
  const inner: Promise<unknown> | undefined = promiseOf(value);
  if (!inner) {
    fulfilPromise(made, value);
    for (const follower of followers) {
      try {
        follower.resolve(value);
      } catch (error) {
        follower.reject(error);
      }
    }
    return;
  }
  if (inner === made) {
    refuseAll(made, followers, new TypeError(CYCLE));
    return;
  }
  const others = followersOf<Follower[]>(inner);
  if (others) {
    others.push({
      resolve: (given) => settleAll(made, followers, given),
      reject: (reason) => refuseAll(made, followers, reason),
    });
    return;
  }
  detached(followAll(made, followers, inner));
}

async function followAll(
  made: Promise<unknown>,
  followers: readonly Follower[],
  value: Promise<unknown>,
): Promise<void> {
  await undefined;
  let given: unknown;
  try {
    given = await value;
  } catch (error) {
    refuseAll(made, followers, error);
    return;
  }
  settleAll(made, followers, given);
}

/** Calls `then` in a microtask of its own; only the first call of the functions it gets does anything. */
async function start(then: Then, made: Promise<unknown>, followers: readonly Follower[]): Promise<
  void
> {
  await undefined;
  let isResolved = false;
  const reject = (reason: unknown): void => {
    if (!isResolved) {
      isResolved = true;
      refuseAll(made, followers, reason);
    }
  };
  try {
    then(
      (value) => {
        if (!isResolved) {
          isResolved = true;
          settleAll(made, followers, value);
        }
      },
      reject,
    );
  } catch (error) {
    reject(error);
  }
}

/** The promise that stands for an object of the program with this `then`. The compiler calls it. */
export function adopted(then: Then): Promise<unknown> {
  const made: Promise<unknown> = pendingPromise();
  const followers: Follower[] = [];
  adoptPromise(made, followers);
  detached(start(then, made, followers));
  return made;
}

/**
 * Whether `value` stands for an object with a `then` that has not settled it yet: these functions run when it does. The
 * compiler calls it.
 */
export function forwarded(
  value: Promise<unknown>,
  resolve: (value: unknown) => void,
  reject: (reason: unknown) => void,
): boolean {
  const followers = followersOf<Follower[]>(value);
  if (!followers) {
    return false;
  }
  followers.push({ resolve, reject });
  return true;
}

export function withResolvers<T>(): Resolvers<T> {
  const promise = pendingPromise<T>();
  let isResolved = false;
  return {
    promise,
    resolve: (value) => {
      if (!isResolved) {
        isResolved = true;
        settle(promise, value);
      }
    },
    reject: (reason) => {
      if (!isResolved) {
        isResolved = true;
        refuse(promise, reason);
      }
    },
  };
}

function made<Made>(
  executor: (
    resolve: (value: Made | PromiseLike<Made>) => void,
    reject: (reason?: unknown) => void,
  ) => void,
): Promise<Made> {
  const { promise, resolve, reject } = withResolvers<Made>();
  try {
    executor(resolve, reject);
  } catch (error) {
    reject(error);
  }
  return promise;
}
export { made as new };

export function resolve$0(): Promise<void> {
  const promise = pendingPromise<void>();
  fulfilPromise(promise, undefined);
  return promise;
}

export function resolve<Self, Made>(value: Self): Promise<Made> {
  const followed = promiseOf<Self, Made>(value);
  if (followed) {
    return followed;
  }
  const promise = pendingPromise<Made>();
  fulfilPromise(promise, retyped(value));
  return promise;
}

export async function reject<T>(reason?: unknown): Promise<T> {
  throw reason;
}

/** A promise that `callback` gives is the one that this gives. */
function attempt<T, A extends unknown[]>(
  callback: (...args: A) => T | PromiseLike<T>,
  ...args: A
): Promise<T> {
  try {
    return resolve<T | PromiseLike<T>, T>(callback(...args));
  } catch (error) {
    return reject<T>(error);
  }
}
export { attempt as try };

export async function then<T, Ok, Bad>(
  self: Promise<T>,
  fulfilled?: ((value: T) => Ok | PromiseLike<Ok>) | null,
  rejected?: ((reason: unknown) => Bad | PromiseLike<Bad>) | null,
): Promise<Ok | Bad> {
  let value: T;
  try {
    value = retyped(await self);
  } catch (error) {
    if (rejected) {
      return rejected(error);
    }
    throw error;
  }
  return fulfilled ? fulfilled(value) : retyped(value);
}

async function caught<T, Bad>(
  self: Promise<T>,
  rejected?: ((reason: unknown) => Bad | PromiseLike<Bad>) | null,
): Promise<T | Bad> {
  try {
    return retyped(await self);
  } catch (error) {
    if (rejected) {
      return rejected(error);
    }
    throw error;
  }
}
export { caught as catch };

/** `value` once `ready` is settled. */
async function passed<T, Ready>(ready: Ready, value: T): Promise<T> {
  await ready;
  return value;
}

async function refused<T, Ready>(ready: Ready, reason: unknown): Promise<T> {
  await ready;
  throw reason;
}

async function ended<T, Returned>(self: Promise<T>, callback?: (() => Returned) | null): Promise<
  T
> {
  let value: T;
  try {
    value = retyped(await self);
  } catch (error) {
    if (callback) {
      return refused<T, Returned>(callback(), error);
    }
    throw error;
  }
  return callback ? passed(callback(), value) : value;
}
export { ended as finally };

/** What `all` gathers: the values it has, in their places, and how many it waits for. */
interface Gathered<Made, Held> {
  promise: Promise<Made>;
  values: (Held | undefined)[];
  left: number;
  isSettled: boolean;
}

async function gather<Made, Held>(
  all: Gathered<Made, Held>,
  value: Held | PromiseLike<Held>,
  place: number,
): Promise<void> {
  try {
    all.values[place] = retyped(await value);
  } catch (error) {
    if (!all.isSettled) {
      all.isSettled = true;
      rejectPromise(all.promise, error);
    }
    return;
  }
  arrived(all);
}

/** One more of the values of `all` is in its place. */
function arrived<Made, Held>(all: Gathered<Made, Held>): void {
  all.left -= 1;
  if (all.left === 0) {
    fulfilPromise(all.promise, listed(all.values));
  }
}

/** The list of `values`, whose places all have one. */
function listed<Made, Held>(values: readonly (Held | undefined)[]): Made {
  const all: Held[] = [];
  for (const value of values) {
    all.push(retyped(value));
  }
  return listOf(all);
}

/** What gathers the values of `count` promises, settled already when there are none. */
function gathering<Made, Held>(count: number): Gathered<Made, Held> {
  const all: Gathered<Made, Held> = {
    promise: pendingPromise<Made>(),
    values: [],
    left: count,
    isSettled: false,
  };
  for (let place = 0; place < count; place += 1) {
    all.values.push(undefined);
  }
  if (count === 0) {
    fulfilPromise(all.promise, listed(all.values));
  }
  return all;
}

export function all<Self, Made, Held>(values: Self): Promise<Made> {
  const given = valuesOf<Self, Held | PromiseLike<Held>>(values);
  const gathered = gathering<Made, Held>(given.length);
  for (let place = 0; place < given.length; place += 1) {
    detached(gather(gathered, elementAt(given, place), place));
  }
  return gathered.promise;
}

export function all$i<Yielded, Made, Held>(values: Iterable<Yielded>): Promise<Made> {
  return all<Yielded[], Made, Held>(from$1(values));
}

async function describe<Made, Held, Settled>(
  all: Gathered<Made, Held>,
  value: Settled | PromiseLike<Settled>,
  place: number,
): Promise<void> {
  let result: PromiseSettledResult<Settled>;
  try {
    result = { status: "fulfilled", value: retyped(await value) };
  } catch (error) {
    result = { status: "rejected", reason: error };
  }
  all.values[place] = retyped(result);
  arrived(all);
}

export function allSettled<Self, Made, Held, Settled>(values: Self): Promise<Made> {
  const given = valuesOf<Self, Settled | PromiseLike<Settled>>(values);
  const gathered = gathering<Made, Held>(given.length);
  for (let place = 0; place < given.length; place += 1) {
    detached(describe(gathered, elementAt(given, place), place));
  }
  return gathered.promise;
}

export function allSettled$i<Yielded, Made, Held, Settled>(values: Iterable<Yielded>): Promise<
  Made
> {
  return allSettled<Yielded[], Made, Held, Settled>(from$1(values));
}

/** What `any` gathers: the errors it has, in their places, and how many promises it waits for. */
interface Attempts<Made> {
  resolvers: Resolvers<Made>;
  errors: unknown[];
  left: number;
}

function rejectAll<Made>(attempts: Attempts<Made>): void {
  const errors: Error[] = [];
  for (const error of attempts.errors) {
    errors.push(retyped(error));
  }
  attempts.resolvers.reject(new AggregateError(errors, "All promises were rejected"));
}

async function tryOne<Made>(
  attempts: Attempts<Made>,
  value: Made | PromiseLike<Made>,
  place: number,
): Promise<void> {
  try {
    attempts.resolvers.resolve(retyped(await value));
  } catch (error) {
    attempts.errors[place] = error;
    attempts.left -= 1;
    if (attempts.left === 0) {
      rejectAll(attempts);
    }
  }
}

export function any<Self, Made>(values: Self): Promise<Made> {
  const given = valuesOf<Self, Made | PromiseLike<Made>>(values);
  const attempts: Attempts<Made> = {
    resolvers: withResolvers<Made>(),
    errors: [],
    left: given.length,
  };
  for (let place = 0; place < given.length; place += 1) {
    attempts.errors.push(undefined);
  }
  if (given.length === 0) {
    rejectAll(attempts);
  }
  for (let place = 0; place < given.length; place += 1) {
    detached(tryOne(attempts, elementAt(given, place), place));
  }
  return attempts.resolvers.promise;
}

export function any$i<Yielded, Made>(values: Iterable<Yielded>): Promise<Made> {
  return any<Yielded[], Made>(from$1(values));
}

async function run<Made>(value: Made | PromiseLike<Made>, resolvers: Resolvers<Made>): Promise<
  void
> {
  try {
    resolvers.resolve(retyped(await value));
  } catch (error) {
    resolvers.reject(error);
  }
}

export function race<Self, Made>(values: Self): Promise<Made> {
  const resolvers = withResolvers<Made>();
  for (const value of valuesOf<Self, Made | PromiseLike<Made>>(values)) {
    detached(run(value, resolvers));
  }
  return resolvers.promise;
}

export function race$i<Yielded, Made>(values: Iterable<Yielded>): Promise<Made> {
  return race<Yielded[], Made>(from$1(values));
}
