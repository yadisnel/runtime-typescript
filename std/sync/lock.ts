import { Semaphore } from "./semaphore.ts";

/** What keeps a lock closed, until it is released. */
export interface LockGuard {
  release(): void;
  [Symbol.dispose](): void;
}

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
