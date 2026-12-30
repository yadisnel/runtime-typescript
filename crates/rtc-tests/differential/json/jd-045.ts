// divergence: JD-045
// A `toJSON` given to an object of `JSON.parse` is not called.

interface Open {
  toJSON?: unknown;
}

function isOpen(value: unknown): value is Open {
  return typeof value === "object" && value !== null;
}

export function run(): string {
  const made = JSON.parse("{\"a\":1,\"toJSON\":0}");
  if (isOpen(made)) {
    made.toJSON = () => "called";
  }
  return JSON.stringify(made);
}

console.log(run());
