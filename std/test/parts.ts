// The parts of a page that a test asked for. They may end after nobody reads the page.

/** Waits for `work`. Whoever made it has its error. */
async function settled(work: Promise<unknown>): Promise<void> {
  await Promise.allSettled([work]);
}

/** The parts of the page of one request. */
export class Parts {
  readonly #works: Promise<void>[] = [];

  add(content: Promise<unknown>): void {
    this.#works.push(settled(content));
  }

  /** Whether there is some part, ended or not. */
  hasSome(): boolean {
    return this.#works.length > 0;
  }

  /** Waits for all of them, and for those that they leave. */
  async allEnded(): Promise<void> {
    for (let waited = 0; waited < this.#works.length;) {
      const works = this.#works.slice(waited);
      waited = this.#works.length;
      await Promise.all(works);
    }
  }
}
