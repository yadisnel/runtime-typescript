// Literals given as an `Error`: the library declares `stack` optional, and none is an instance of the class.
function shown(error: Error): string {
  return `${error.name}:${error.message}:${error.stack === undefined}:${error instanceof Error}`;
}

// `throw` of a value that is not an `Error` throws a `TypeError` (JD-004).
function caught(error: Error): string {
  try {
    throw error;
  } catch (thrown) {
    return thrown instanceof TypeError ? "not an Error" : `${thrown === error}`;
  }
}

export function run(): string {
  const plain: Error = { name: "Plain", message: "a literal" };
  const traced: Error = { name: "Traced", message: "with a stack", stack: "at main" };
  const outer = new Error("outer", { cause: plain });
  const parts = [
    shown(plain),
    shown(traced),
    shown(new TypeError("made")),
    outer.cause === plain ? plain.message : "another cause",
    plain.toString(),
    String(traced),
    JSON.stringify(plain),
    caught(plain),
    caught(new RangeError("made")),
  ];
  return parts.join("\n");
}
