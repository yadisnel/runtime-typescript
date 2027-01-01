// The functions of a global that a constant or a pattern holds take every argument that a call of the member takes.

export function run(): string {
  const lines: string[] = [];
  const { stringify, parse } = JSON;
  const read = JSON.parse;
  const show: (value: unknown) => string = JSON.stringify;
  lines.push(stringify([1]), stringify({ a: 1 }, undefined, 2), stringify({ a: 1, b: 2 }, ["b"]));
  lines.push(stringify(read("[1,2]", (key, value) => (key === "0" ? 5 : value))), stringify(parse("3")));
  lines.push([1, "a"].map((value) => show(value)).join(), ["x", null].map(show).join());
  const { isInteger, parseFloat: real } = Number;
  lines.push([isInteger(3), isInteger(3.5), real("2.5x")].join());
  const { fromCharCode } = String;
  const { asIntN } = BigInt;
  lines.push(fromCharCode(72, 105), `${asIntN(8, 255n)}`);
  const { isView } = ArrayBuffer;
  const { max, PI } = Math;
  lines.push([isView(new Uint8Array(1)), isView(3), max(1, 2, 3), PI > 3].join());
  return lines.join("\n");
}
