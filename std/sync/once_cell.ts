/** What a cell has when it is not empty. */
interface Kept<T> {
  readonly value: T;
}

/**
 * A value that is made once, the first time somebody asks for it.
 * @example
 * ```ts
 * const settings = new OnceCell<string>();
 * console.log(await settings.getOrInit(async () => "loaded")); // loaded
 * console.log(settings.get()); // loaded
 * ```
 */
export class OnceCell<T> {
  private kept: Kept<T> | undefined = undefined;
  private initializing: Promise<T> | undefined = undefined;

  get(): T | undefined {
    return this.kept?.value;
  }

  async getOrInit(f: () => Promise<T>): Promise<T> {
    if (this.kept !== undefined) {
      return this.kept.value;
    }
    this.initializing ??= this.initialize(f);
    return await this.initializing;
  }

  set(v: T): boolean {
    if (this.kept !== undefined || this.initializing !== undefined) {
      return false;
    }
    this.kept = { value: v };
    return true;
  }

  private async initialize(f: () => Promise<T>): Promise<T> {
    try {
      const value = await started(f);
      this.kept = { value };
      return value;
    } finally {
      this.initializing = undefined;
    }
  }
}

/** Calls `f`, whose error is that of the promise also when `f` throws it before it gives one. */
async function started<T>(f: () => Promise<T>): Promise<T> {
  return await f();
}
