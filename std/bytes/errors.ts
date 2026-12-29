// The errors of `rt:bytes`, each with its code of `runtime-error-codes.md`.

function rangeError(message: string, code: string): RangeError {
  const error = new RangeError(message);
  error.code = code;
  return error;
}

/** Checks that `place` is one of `length` bytes. */
export function checkPlace(place: i64, length: i64): void {
  if (place < 0 || place >= length) {
    throw rangeError(
      `The index ${place} is out of range for a length of ${length}`,
      "ERR_INDEX_RANGE",
    );
  }
}

/** Checks that `count` is a number of bytes from 0 to `most`. */
export function checkCount(count: i64, most: i64): void {
  if (count < 0 || count > most) {
    throw rangeError(`The number ${count} is not one from 0 to ${most}`, "ERR_INDEX_RANGE");
  }
}

export function pastEnd(asked: i64, left: i64): RangeError {
  return rangeError(`A read of ${asked} bytes with ${left} left`, "ERR_UNEXPECTED_END");
}

export function tooLarge(type: string): RangeError {
  return rangeError(`The integer read does not fit in ${type}`, "ERR_INT_RANGE");
}

/** Checks that an integer goes from `least` to `greatest`. */
export function checkInteger(value: i64, least: i64, greatest: i64, type: string): void {
  if (value < least || value > greatest) {
    throw rangeError(`${value} is out of the range of ${type}`, "ERR_INT_RANGE");
  }
}
