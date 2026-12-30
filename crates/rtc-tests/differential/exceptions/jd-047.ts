// divergence: JD-047
// The name given to an error is not enumerable.

class Wrong extends Error {
  constructor() {
    super("wrong");
    this.name = "Wrong";
  }
}

export function run(): string {
  return JSON.stringify(new Wrong());
}

console.log(run());
