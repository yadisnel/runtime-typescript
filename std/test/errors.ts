// The errors of `rt:test` (055 FR-003, FR-008).

/**
 * A value that is not what a test expects.
 * @example
 * ```ts
 * test("a wrong sum", () => {
 *   expect(() => expect(1 + 1).toBe(3)).toThrow();
 * });
 * ```
 */
export class ExpectationError extends Error {
  override readonly code = "ERR_EXPECTATION";

  constructor(message: string) {
    super(message);
    this.name = "ExpectationError";
  }
}

/** The error of a test that asks not to run. */
export function skipped(reason: string): Error {
  const error = new Error(`No test is skipped; fix it or delete it: ${reason}`);
  error.code = "ERR_TEST_SKIP";
  return error;
}

/** What a browser did not do. */
export function browserError(message: string): Error {
  const error = new Error(message);
  error.code = "ERR_TEST_BROWSER";
  return error;
}

/** What is wrong with the use of `testServer`. */
export function serverError(message: string): Error {
  const error = new Error(message);
  error.code = "ERR_TEST_SERVER";
  return error;
}
