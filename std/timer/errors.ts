/**
 * What `timeout` and `withTimeout` reject with when the time ends.
 * @example
 * ```ts
 * try {
 *   await timeout(new Promise<void>(() => {}), 5);
 * } catch (error) {
 *   console.log(error instanceof TimeoutError); // true
 * }
 * ```
 */
export class TimeoutError extends Error {
  override readonly name: string = "TimeoutError";
  override code: "ERR_TIMEOUT" = "ERR_TIMEOUT";
}
