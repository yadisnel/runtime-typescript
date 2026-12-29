// The errors of `rt:sync`, each with its code of `runtime-error-codes.md`.

export function channelClosed(): Error {
  const error = new Error("The channel is closed");
  error.code = "ERR_CHANNEL_CLOSED";
  return error;
}

export function badPermits(message: string): RangeError {
  const error = new RangeError(message);
  error.code = "ERR_PERMITS";
  return error;
}
