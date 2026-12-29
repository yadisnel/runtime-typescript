// The errors of `rt:encoding`, each with its code of `runtime-error-codes.md`.

export type EncodingCode =
  | "ERR_BASE32"
  | "ERR_BASE64"
  | "ERR_CSV"
  | "ERR_HEX"
  | "ERR_MSGPACK"
  | "ERR_PROTOBUF"
  | "ERR_UTF16";

export function malformed(message: string, code: EncodingCode): SyntaxError {
  const error = new SyntaxError(message);
  error.code = code;
  return error;
}

/** The error of a value that a format has no form for. */
export function unfit(
  message: string,
  code: "ERR_CSV_VALUE" | "ERR_MSGPACK_VALUE" | "ERR_PROTOBUF_VALUE",
): TypeError {
  const error = new TypeError(message);
  error.code = code;
  return error;
}
