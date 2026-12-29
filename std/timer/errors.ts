/** What `timeout` and `withTimeout` reject with when the time ends. */
export class TimeoutError extends Error {
  override readonly name: string = "TimeoutError";
  override code: "ERR_TIMEOUT" = "ERR_TIMEOUT";
}
