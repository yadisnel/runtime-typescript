// The properties of a list that the program sees as an object are its elements, as those of an array.

function described(value: object): string {
  const entries = Object.entries(value).map(([name, held]) => `${name}=${typeof held}`);
  return `${Object.keys(value).join(" ")} (${entries.join(" ")}) ${Object.values(value).length}`;
}

export function run(): string {
  const pair: [string, boolean] = ["a", true];
  return [
    described([1, 2]),
    described(["x"]),
    described([]),
    described([[1], [2, 3]]),
    described(pair),
    described({ a: 1, b: "x" }),
  ].join("\n");
}
