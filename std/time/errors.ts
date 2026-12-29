// The errors of `rt:time`, each with its code of `runtime-error-codes.md`.

function coded<E extends Error>(error: E, code: string): E {
  error.code = code;
  return error;
}

/** A value out of the calendar, of the range of the module or of what another value admits. */
export function outOfRange(message: string): RangeError {
  return coded(new RangeError(message), "ERR_TIME_RANGE");
}

/** `text` is not a `kind`. */
export function notA(kind: string, text: string): SyntaxError {
  return coded(new SyntaxError(`${JSON.stringify(text)} is not ${kind}`), "ERR_TIME_PARSE");
}

export function unknownZone(id: string): RangeError {
  return coded(new RangeError(`There is no time zone ${JSON.stringify(id)}`), "ERR_TZ_UNKNOWN");
}

export function inGap(time: string, zone: string): RangeError {
  return coded(
    new RangeError(`The clocks of ${zone} do not show ${time} or show it twice`),
    "ERR_TZ_GAP",
  );
}

export function badPattern(message: string): SyntaxError {
  return coded(new SyntaxError(message), "ERR_FORMAT");
}
