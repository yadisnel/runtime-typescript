// How many things run at once in a core. The others wait in the order that they came, for some time.

interface Waiting {
  readonly start: (isIn: boolean) => void;
}

export class Slots {
  #free: i32;
  #queue: readonly Waiting[] = [];

  constructor(count: i32) {
    this.#free = count;
  }

  /** What `work` gives, or null when it has had no place in `patience` milliseconds. */
  async run<T>(work: () => Promise<T>, patience: number): Promise<{ readonly value: T } | null> {
    if (!await this.#enter(patience)) {
      return null;
    }
    try {
      return { value: await work() };
    } finally {
      this.#leave();
    }
  }

  async #enter(patience: number): Promise<boolean> {
    if (this.#free > 0) {
      this.#free -= 1;
      return true;
    }
    return await new Promise<boolean>((resolve) => {
      const timer = setTimeout(
        () => {
          this.#queue = this.#queue.filter((one) => one !== me);
          resolve(false);
        },
        patience,
      );
      const me: Waiting = {
        start: (isIn) => {
          clearTimeout(timer);
          resolve(isIn);
        },
      };
      this.#queue = [...this.#queue, me];
    });
  }

  /** The place goes to the one that has waited the longest. */
  #leave(): void {
    const [next, ...rest] = this.#queue;
    if (next === undefined) {
      this.#free += 1;
      return;
    }
    this.#queue = rest;
    next.start(true);
  }
}
