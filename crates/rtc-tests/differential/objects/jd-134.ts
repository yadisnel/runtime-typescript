// divergence: JD-134
// The copy of an object has the properties that its type declares.

export function run(): string {
  const whole = { size: 1, name: "a" };
  const shown: { size: number } = whole;
  const spread = { ...shown };
  const { ...rest } = shown;
  const assigned = Object.assign({ more: true }, shown);
  return [shown, spread, rest, assigned].map((value) => JSON.stringify(value)).join();
}

console.log(run());
