// The errors of `configureLog` (038).

/** The error of a text that is no level, nor a module with its level. */
export function badLevel(text: string): Error {
  const error = new TypeError(
    `"${text}" is not a level of the log. The levels are trace, debug, info, warn, error, fatal and off`,
  );
  error.code = "ERR_LOG_LEVEL";
  return error;
}

/** The error of a number of the options that is out of its range. */
export function badNumber(message: string): Error {
  const error = new RangeError(message);
  error.code = "ERR_OUT_OF_RANGE";
  return error;
}

/** The error of a file that does not open. */
export function badOutput(file: string, why: string): Error {
  const error = new Error(`The log cannot write to "${file}": ${why}`);
  error.code = "ERR_LOG_OUTPUT";
  return error;
}
