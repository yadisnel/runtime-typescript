// divergence: JD-152
// A class of errors with a getter for a property that the constructor of `Error` gives a value to.
class Quiet extends Error {
  override get message(): string {
    return "quiet";
  }
}

export function run(): string {
  const plain = new Quiet();
  const given: Error = new Quiet("given");
  return [plain.message, String(plain), given.message, String(given)].join("|");
}

console.log(run());
