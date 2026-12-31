// Work that belongs to the core although a request asks for it. The operations of the code of a request end with it,
// and so do those of the promises and the timers that the code makes. What this loop calls is code of the core.
import { detached, taskContext } from "./native.ts";
import { inside } from "./task_local.ts";

const asked: (() => void)[] = [];
let change = Promise.withResolvers<void>();

async function serve(): Promise<void> {
  while (true) {
    await change.promise;
    change = Promise.withResolvers<void>();
    for (const f of asked.splice(0, asked.length)) {
      f();
    }
  }
}

detached(serve());

/** Calls `f`, which does not throw, soon and as code of the core. */
export function asCore(f: () => void): void {
  asked.push(f);
  change.resolve();
}

async function told<T>(
  f: () => Promise<T>,
  resolve: (value: T) => void,
  reject: (error: unknown) => void,
): Promise<void> {
  try {
    resolve(await f());
  } catch (error) {
    reject(error);
  }
}

/**
 * What `f` gives, for work that several requests wait for. It is code of the core, so it goes on when the one that asked for
 * it first ends, and it has the values of `TaskLocal` of the code that calls this.
 */
export function shared<T>(f: () => Promise<T>): Promise<T> {
  const { promise, resolve, reject } = Promise.withResolvers<T>();
  const call = taskContext();
  asCore(() => detached(inside(call, () => told(f, resolve, reject))));
  return promise;
}
