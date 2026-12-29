// The errors of `rt:encoding`, each with its code of `runtime-error-codes.md`.

export type EncodingCode = "ERR_BASE32" | "ERR_BASE64" | "ERR_CSV" | "ERR_HEX" | "ERR_UTF16";

export function malformed(message: string, code: EncodingCode): SyntaxError {
  const error = new SyntaxError(message);
  error.code = code;
  return error;
}
