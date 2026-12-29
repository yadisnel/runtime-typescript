// The errors of `rt:test` (055 FR-003, FR-008).

/** A value that is not what a test expects. */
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
