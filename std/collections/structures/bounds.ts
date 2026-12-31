/** The error of a position out of a structure of `length` elements. */
function outOfRange(place: i64, length: i64): RangeError {
  const error = new RangeError(`The index ${place} is out of range for a length of ${length}`);
  error.code = "ERR_INDEX_RANGE";
  return error;
}

/** Checks that `place` is one of `length` positions. */
export function checkPlace(place: i64, length: i64): void {
  if (place < 0 || place >= length) {
    throw outOfRange(place, length);
  }
}

/** Checks that `count`, a size or a position that may make the structure grow, is not negative. */
export function checkCount(count: i64): void {
  if (count < 0) {
    const error = new RangeError(`The number ${count} is less than 0`);
    error.code = "ERR_INDEX_RANGE";
    throw error;
  }
}

/** Checks that the function of the program that was just called left the structure as it was. */
export function checkUnchanged(isUnchanged: boolean): void {
  if (!isUnchanged) {
    const error = new TypeError(
      "A function that a collection calls while it works changed that collection",
    );
    error.code = "ERR_INVALID_STATE";
    throw error;
  }
}
