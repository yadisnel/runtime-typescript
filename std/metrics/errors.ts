// The errors of `rt:metrics` (053).

/** The error of a metric that is declared or used wrongly. */
export function badMetric(message: string): Error {
  const error = new TypeError(message);
  error.code = "ERR_METRIC";
  return error;
}

/** The error of a counter that would go down. */
export function goesDown(name: string): Error {
  const error = new RangeError(`The counter "${name}" only goes up`);
  error.code = "ERR_OUT_OF_RANGE";
  return error;
}
