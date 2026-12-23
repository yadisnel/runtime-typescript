// `Error.stackTraceLimit` is of the runtime. With 0 the stack of an error is its first line, as in Node.
class Missing extends Error {
  constructor(readonly key: string) {
    super(`no ${key}`);
    this.name = "Missing";
  }
}

function stackOf(error: Error): string {
  return error.stack ?? "none";
}

export function run(): string {
  const before = Error.stackTraceLimit;
  Error.stackTraceLimit = 0;
  const plain = stackOf(new Error("plain"));
  const typed = stackOf(new TypeError("typed"));
  const empty = stackOf(new RangeError());
  const limit = Error.stackTraceLimit;
  Error.stackTraceLimit += 5;
  const added = Error.stackTraceLimit;
  Error.stackTraceLimit = before;
  const missing = new Missing("id");
  return `${plain}|${typed}|${empty}|${limit}|${added}|${Error.stackTraceLimit === before}|${missing.name}`;
}
