import { Semaphore } from "./semaphore.ts";

/** What keeps a lock closed, until it is released. */
export interface LockGuard {
  release(): void;
  [Symbol.dispose](): void;
}

/**
 * Lets one task at a time through, in the order in which they ask.
 * @example
 * ```ts
 * const lock = new AsyncLock();
 * const saved = await lock.withLock(async () => "saved");
 * console.log(saved); // saved
 * console.log(lock.locked); // false
 * ```
 */
export class AsyncLock {
  /** The one that has the only permit has the lock. */
  private readonly turns: Semaphore = new Semaphore(1);

  get locked(): boolean {
    return this.turns.available === 0;
  }

  lock(signal?: AbortSignal): Promise<LockGuard> {
    return this.turns.acquire(1, signal);
  }

  tryLock(): LockGuard | null {
    return this.turns.tryAcquire();
  }

  withLock<T>(f: () => Promise<T>): Promise<T> {
    return this.turns.withPermit(f);
  }
}
