// divergence: JD-032
// The keys of an enum with a computed member.

enum Size {
  Small = 1,
  Text = "abc".length,
}

export function run(): string {
  return `${Object.keys(Size).join()} ${Size[3]}`;
}

console.log(run());
