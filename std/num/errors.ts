// The errors of `rt:num`, each with its code of `runtime-error-codes.md`.

export function outOfRange(value: string, type: string): RangeError {
  const error = new RangeError(`${value} is out of the range of ${type}`);
  error.code = "ERR_INT_RANGE";
  return error;
}

export function notFinite(value: number, type: string): RangeError {
  const error = new RangeError(`${value} has no value of ${type}`);
  error.code = "ERR_NOT_FINITE";
  return error;
}

export function notNumber(text: string, type: string): SyntaxError {
  const error = new SyntaxError(`"${text}" is not a number of ${type}`);
  error.code = "ERR_NUM_PARSE";
  return error;
}

export function badRadix(radix: number): RangeError {
  const error = new RangeError(`The radix ${radix} is not one from 2 to 36`);
  error.code = "ERR_RADIX";
  return error;
}

export function divisionByZero(): RangeError {
  const error = new RangeError("Division by zero");
  error.code = "ERR_DIV_ZERO";
  return error;
}

export function outOfBigint(message: string): RangeError {
  const error = new RangeError(message);
  error.code = "ERR_BIGINT_RANGE";
  return error;
}
