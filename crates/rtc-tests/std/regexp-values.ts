// Values that come from the outside of the class.
export function run(): string {
  const re = /a/g;
  const out: string[] = [];
  out.push(`${Object.keys(re).length} ${JSON.stringify(re)} ${JSON.stringify({ m: new Map([[1, 2]]) })}`);
  out.push(`${Object.keys(new Map([[1, 2]])).length} ${re instanceof RegExp} ${typeof re}`);
  const made: RegExp[] = [/x/, new RegExp("y")];
  out.push(made.map((one) => one.source).join(","));
  out.push(`${made.some((one) => one.test("y"))} ${made.map(String).join(" ")}`);
  const by: { pattern?: RegExp } = { pattern: /q/i };
  out.push(`${by.pattern?.test("Q")} ${by.pattern?.flags}`);
  return out.join("\n");
}
