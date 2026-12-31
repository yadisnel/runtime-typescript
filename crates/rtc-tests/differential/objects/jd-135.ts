// divergence: JD-135
// A method of a promise that an `unknown` holds is no value, though the promise has it.

function readThen(value: unknown): string {
  if (typeof value !== "object" || value === null || !("then" in value)) {
    return "none";
  }
  const kind = typeof value.then;
  try {
    const { then } = value;
    return `${kind} ${typeof then}`;
  } catch (error) {
    return error instanceof TypeError ? `${kind} ${error.name}: ${error.message}` : "another error";
  }
}

export function run(): string {
  return [readThen(Promise.resolve(1)), readThen({ then: 1 }), readThen({})].join();
}

console.log(run());
