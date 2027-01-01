// Every class of errors of the contract, with each of its members.

class NotFound extends RangeError {
  constructor(readonly path: string, options?: { cause?: unknown }) {
    super(`no ${path}`, options);
    this.name = "NotFound";
  }
}

function told(error: Error): string {
  const kinds = [
    error instanceof TypeError ? "type" : "",
    error instanceof RangeError ? "range" : "",
    error instanceof SyntaxError ? "syntax" : "",
    error instanceof ReferenceError ? "reference" : "",
    error instanceof URIError ? "uri" : "",
    error instanceof EvalError ? "eval" : "",
    error instanceof AggregateError ? `aggregate of ${error.errors.map((one) => one.message).join("+")}` : "",
    error instanceof SuppressedError ? `suppressed ${String(error.suppressed)} by ${String(error.error)}` : "",
  ].filter((kind) => kind !== "");
  const cause = error.cause instanceof Error ? error.cause.message : "-";
  return `${error.name}|${error.message}|${error.toString()}|${String(error)}|${kinds.join()}|${cause}`;
}

function caught(run: () => void): string {
  try {
    run();
    return "nothing";
  } catch (error) {
    return error instanceof Error ? `${error.name}: ${error instanceof URIError}` : "no error";
  }
}

export function run(): string {
  const cause = new Error("cause");
  const renamed = new Error("message");
  renamed.name = "";
  const bare = new Error();
  const coded = new Error("coded");
  coded.name = "Coded";
  coded.message = "changed";
  const all: Error[] = [
    bare,
    new Error("one", { cause }),
    new TypeError("two", { cause }),
    new RangeError(),
    new SyntaxError("four"),
    new ReferenceError("five", {}),
    new URIError("six"),
    new EvalError("seven", { cause }),
    new AggregateError([bare, cause], "eight", { cause }),
    new AggregateError(new Set([cause]).values()),
    new SuppressedError(new TypeError("late"), cause, "nine"),
    new SuppressedError(cause, bare),
    new NotFound("/x", { cause }),
    renamed,
    coded,
  ];
  const stack = new TypeError("first line").stack ?? "";
  return [
    ...all.map(told),
    caught(() => decodeURIComponent("%")),
    caught(() => encodeURI("\ud800")),
    stack.startsWith("TypeError: first line\n"),
    all.every((error) => error instanceof Error),
  ].join("\n");
}
