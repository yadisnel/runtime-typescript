// What `console` writes of an error whose `cause` is no error is what Node writes.
export function run(): string {
  const limit = Error.stackTraceLimit;
  Error.stackTraceLimit = 0;
  const loop: { error?: Error } = {};
  loop.error = new Error("round", { cause: loop });
  const made = [
    new Error("n", { cause: 5 }),
    new Error("t", { cause: "why" }),
    new Error("o", { cause: { a: [1, 2] } }),
    new Error("u", { cause: undefined }),
    new Error("without"),
    loop.error,
  ];
  for (const error of made) {
    console.log(error);
  }
  console.log([made[0], { e: made[1] }]);
  console.log(new Error("long", { cause: "x".repeat(80) }));
  // A stack never has a cause that is no error.
  console.log(made.map((error) => error.stack ?? "").join());
  Error.stackTraceLimit = limit;
  console.log({ traced: new Error("traced", { cause: [1, 2] }) });
  return "";
}
