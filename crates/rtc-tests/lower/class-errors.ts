// The error classes: extended, called without `new`, with a cause, a code and a `toString` of their own.
class HttpError extends Error {
  override name = "HttpError";
  constructor(readonly status: number, message: string, cause: Error) {
    super(message, { cause });
  }
  self(): this {
    return this;
  }
}
class NotFound extends HttpError {
  constructor(path: string) {
    super(404, `no ${path}`, new SyntaxError("parse"));
  }
  override toString(): string {
    return `<${super.toString()}>`;
  }
}
class Plain extends TypeError {}
function describe(e: Error): string {
  const cause = e.cause instanceof Error ? e.cause.message : "-";
  return `${e.name}|${e.message}|${cause}|${e.code ?? "-"}|${e.toString()}`;
}
export function run(): string {
  const inner = new RangeError("inner");
  const http = new HttpError(500, "broken", inner);
  const plain = new Plain("plain");
  plain.code = "E_PLAIN";
  const lost = new SuppressedError(plain, inner);
  const all: Error[] = [new Error(), Error("called"), TypeError(), http.self(), new NotFound("/x"), plain, lost];
  let out = `${describe(inner)};`;
  for (const e of all) {
    out += `${describe(e)}|${e instanceof TypeError}|${e instanceof HttpError}|${e instanceof Error};`;
  }
  const same = { name: "Same", message: "shape", stack: "", toString: (): string => "own" };
  out += `${describe(same)};${lost.error === plain}${lost.suppressed === inner}${http.self().status}`;
  inner.name = "";
  return `${out};${inner.toString()};${new Error("", { cause: inner }).cause === inner}`;
}
