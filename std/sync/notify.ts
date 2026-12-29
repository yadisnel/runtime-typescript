import { Line } from "./line.ts";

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

  async wait(): Promise<void> {
    if (this.isNotified) {
      this.isNotified = false;
      return;
    }
    const { promise, resolve } = Promise.withResolvers<void>();
    this.line.add(() => resolve());
    await promise;
  }
}
