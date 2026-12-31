// divergence: JD-149
// The names by value of a member that is calculated when the program runs are not listed.

const text = "four";

enum Side {
  Left,
  Size = text.length,
}

export function run(): string {
  return `${Object.keys(Side).sort().join()};${JSON.stringify(Side)};${Side[Side.Size]}`;
}

console.log(run());
