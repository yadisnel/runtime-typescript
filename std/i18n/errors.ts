// The errors of `rt:i18n` (049).

export function patternError(message: string): SyntaxError {
  const error = new SyntaxError(message);
  error.code = "ERR_I18N_SYNTAX";
  return error;
}

export function keyError(key: string): RangeError {
  const error = new RangeError(`No message has the key \`${key}\``);
  error.code = "ERR_I18N_KEY";
  return error;
}

export function placeholderError(name: string, expected: string): TypeError {
  const error = new TypeError(`The message takes ${expected} for \`${name}\``);
  error.code = "ERR_I18N_PLACEHOLDER";
  return error;
}
