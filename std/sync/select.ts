import { onAborted } from "./aborted.ts";
import { branchOf, detached, elementAt, keysOf, valuesOf } from "./native.ts";

/** Which branch of a `select` was the first one, and its value. */
export type SelectResult<T extends { [K in keyof T]: Promise<unknown> }> = {
  [K in keyof T & string]: { readonly key: K; readonly value: Awaited<T[K]> };
}[keyof T & string];

/** What settles the promise of a `select`; only the first call does anything. */
interface First<Result> {
  readonly resolve: (value: Result) => void;
  readonly reject: (error: unknown) => void;
}

/** Settles `first` when `branch`, the one called `name`, is settled. */
async function follow<Result, Value>(
  first: First<Result>,
  name: string,
  branch: Promise<Value>,
): Promise<void> {
  try {
    first.resolve(branchOf<Result, Value>(name, await branch));
  } catch (error) {
    first.reject(error);
  }
}

/**
 * Waits for the first of several promises, and says which one it was.
 * @example
 * ```ts
 * const jobs = new Channel<string>(1);
 * await jobs.send("build");
 * const done = await select({ job: jobs.recv(), stopped: new Promise<void>(() => {}) });
 * console.log(done.key); // job
 * ```
 */
export async function select<T extends { [K in keyof T]: Promise<unknown> }>(
  branches: T,
  signal?: AbortSignal,
): Promise<SelectResult<T>> {
  signal?.throwIfAborted();
  const { promise, resolve, reject } = Promise.withResolvers<SelectResult<T>>();
  const first: First<SelectResult<T>> = { resolve, reject };
  const names = keysOf(branches);
  const tasks = valuesOf<T, Promise<Awaited<T[keyof T]>>>(branches);
  for (let at = 0; at < names.length; at += 1) {
    detached(follow(first, elementAt(names, at), elementAt(tasks, at)));
  }
  const forget = onAborted(signal, () => reject(signal?.reason));
  try {
    return await promise;
  } finally {
    forget();
  }
}
