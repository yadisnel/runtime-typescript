import { badPermits } from "./errors.ts";
import { Line } from "./line.ts";
import { turn } from "./turn.ts";

/** An `acquire` that waits. */
interface Asked {
  readonly permits: i32;
  readonly give: () => void;
}

let made: (permits: i32, giveBack: (permits: i32) => void) => Permit;

/**
 * Some permits of a semaphore, until they are released.
 * @example
 * ```ts
 * const slots = new Semaphore(2);
 * const permit = await slots.acquire();
 * console.log(slots.available); // 1
 * permit.release();
 * console.log(slots.available); // 2
 * ```
 */
export class Permit {
  private readonly permits: i32;
  private readonly giveBack: (permits: i32) => void;
  private isReleased = false;

  static {
    made = (permits, giveBack) => new Permit(permits, giveBack);
  }

  private constructor(permits: i32, giveBack: (permits: i32) => void) {
    this.permits = permits;
    this.giveBack = giveBack;
  }

  release(): void {
    if (!this.isReleased) {
      this.isReleased = true;
      this.giveBack(this.permits);
    }
  }

  [Symbol.dispose](): void {
    this.release();
  }
}

/**
 * Lets a number of tasks through at the same time; the others wait for their turn.
 * @example
 * ```ts
 * const downloads = new Semaphore(3);
 * const name = await downloads.withPermit(async () => "report.pdf");
 * console.log(name); // report.pdf
 * ```
 */
export class Semaphore {
  private readonly permits: i32;
  private free: i32;
  private readonly line: Line<Asked> = new Line<Asked>();
  private readonly giveBack = (permits: i32): void => {
    this.free += permits;
    this.serve();
  };

  constructor(permits: i32) {
    if (permits <= 0) {
      throw badPermits(`A semaphore cannot have ${permits} permits`);
    }
    this.permits = permits;
    this.free = permits;
  }

  get available(): i32 {
    return this.free;
  }

  async acquire(n: i32 = 1, signal?: AbortSignal): Promise<Permit> {
    this.check(n);
    signal?.throwIfAborted();
    if (!this.take(n)) {
      // The one that leaves may have been the first, with others behind that ask for less.
      await turn(this.line, (give): Asked => ({ permits: n, give }), signal, () => this.serve());
    }
    return made(n, this.giveBack);
  }

  tryAcquire(n: i32 = 1): Permit | null {
    this.check(n);
    return this.take(n) ? made(n, this.giveBack) : null;
  }

  async withPermit<T>(f: () => Promise<T>): Promise<T> {
    using _permit = await this.acquire();
    return await f();
  }

  private check(permits: i32): void {
    if (permits <= 0 || permits > this.permits) {
      throw badPermits(`A semaphore of ${this.permits} permits cannot give ${permits}`);
    }
  }

  /** Takes permits when there are enough and nobody waits for others. */
  private take(permits: i32): boolean {
    if (!this.line.isEmpty || permits > this.free) {
      return false;
    }
    this.free -= permits;
    return true;
  }

  /** Gives permits to the first ones of the line, while there are enough for the first. */
  private serve(): void {
    for (let asked = this.line.first; asked !== undefined; asked = this.line.first) {
      if (asked.permits > this.free) {
        return;
      }
      this.line.take();
      this.free -= asked.permits;
      asked.give();
    }
  }
}
