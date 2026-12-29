// divergence: JD-058
// A type guard makes a value of its type.

interface Point {
  x: number;
}

function isPoint(value: unknown): value is Point {
  return typeof value === "object" && value !== null && "x" in value;
}

export function run(): string {
  const value: unknown = JSON.parse(`{"x":1,"y":2}`);
  return isPoint(value) ? JSON.stringify(value) : "no point";
}

console.log(run());
