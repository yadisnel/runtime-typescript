// A function that notes its calls (055 FR-001).

/** What a mock keeps of the calls of its function. */
export class MockFn<A extends unknown[], R> {
  /** The function to give to the code that is tested. */
  readonly fn: (...a: A) => R;
  /** The arguments of each call, in order. */
  readonly calls: A[] = [];
  /** What each call that did not throw gave, in order. */
  readonly returns: R[] = [];
  #run: ((...a: A) => R) | undefined;

  constructor(impl?: (...a: A) => R) {
    this.#run = impl;
    this.fn = (...a) => this.#note(a);
  }

  /** Gives the function that the calls run from now on. */
  mockImplementation(impl: (...a: A) => R): void {
    this.#run = impl;
  }

  #note(a: A): R {
    this.calls.push(a);
    const run = this.#run;
    if (run === undefined) {
      throw new Error(
        "the mock has no implementation: give one to mockFn or to mockImplementation",
      );
    }
    const value = run(...a);
    this.returns.push(value);
    return value;
  }
}

/** A function that notes its calls and runs `impl`. Until it has one, a call throws. */
export function mockFn<A extends unknown[], R>(impl?: (...a: A) => R): MockFn<A, R> {
  return new MockFn(impl);
}
