import { Line } from "./line.ts";
import { turn } from "./turn.ts";

/**
 * Wakes the tasks that wait for something to happen.
 * @example
 * ```ts
 * const ready = new Notify();
 * const waiting = ready.wait();
 * ready.notifyAll();
 * await waiting;
 * ```
 */
export class Notify {
  private readonly line: Line<() => void> = new Line<() => void>();
  /** Whether `notifyOne` was called when nobody waited. */
  private isNotified = false;

  notifyOne(): void {
    const wake = this.line.take();
    if (wake === undefined) {
      this.isNotified = true;
    } else {
      wake();
    }
  }

  notifyAll(): void {
    for (let wake = this.line.take(); wake !== undefined; wake = this.line.take()) {
      wake();
    }
  }

  async wait(signal?: AbortSignal): Promise<void> {
    signal?.throwIfAborted();
    if (this.isNotified) {
      this.isNotified = false;
      return;
    }
    await turn(this.line, (wake) => wake, signal, () => {});
  }
}
