// The errors of `rt:trace` (053).

/** The error of a part of the traces that is not one. */
export function badRatio(): Error {
  const error = new RangeError("The `ratio` of the traces that are kept goes from 0 to 1");
  error.code = "ERR_OUT_OF_RANGE";
  return error;
}

/** The error of a setting that cannot be used, by its name. */
export function badTelemetry(name: string, expected: string): Error {
  const error = new TypeError(`${name} is not ${expected}`);
  error.code = "ERR_TELEMETRY";
  return error;
}
