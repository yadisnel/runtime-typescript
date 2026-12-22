// The exports of `rt:sync` as its contracts declare them, for the programs of the suites until `std/sync` exists.

export declare function select<T extends { [K in keyof T]: Promise<unknown> }>(branches: T, signal?: AbortSignal): Promise<SelectResult<T>>;

export declare class Channel<T> {
  constructor(capacity?: i32);
  send(v: T): Promise<void>;
  trySend(v: T): boolean;
  recv(): Promise<T | undefined>;
  tryRecv(): T | undefined;
  close(): void;
  readonly closed: boolean;
  readonly length: i32;
}

export declare class Semaphore {
  constructor(permits: i32);
  acquire(n?: i32, signal?: AbortSignal): Promise<Permit>;
  tryAcquire(n?: i32): Permit | null;
  readonly available: i32;
  withPermit<T>(f: () => Promise<T>): Promise<T>;
}

export declare class Permit {
  release(): void;
}

export declare class AsyncLock {
  constructor();
  lock(signal?: AbortSignal): Promise<LockGuard>;
  tryLock(): LockGuard | null;
  withLock<T>(f: () => Promise<T>): Promise<T>;
  readonly locked: boolean;
}

export declare class Notify {
  constructor();
  notifyOne(): void;
  notifyAll(): void;
  wait(signal?: AbortSignal): Promise<void>;
}

export declare class OnceCell<T> {
  constructor();
  get(): T | undefined;
  getOrInit(f: () => Promise<T>): Promise<T>;
  set(v: T): boolean;
}

// What the contracts name and do not declare.

export interface LockGuard { release(): void }
export type SelectResult<T extends { [K in keyof T]: Promise<unknown> }> = { [K in keyof T & string]: { readonly key: K; readonly value: Awaited<T[K]> } }[keyof T & string];
