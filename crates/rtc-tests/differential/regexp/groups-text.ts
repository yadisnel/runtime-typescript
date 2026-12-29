// The JSON of the groups with a name: one that took no part is left out.

export function run(): string {
  const lines: string[] = [];
  const match = /(?<a>x)|(?<b>y)/.exec("x");
  const groups = match?.groups;
  lines.push(`${groups?.a}`);
  lines.push(`${groups?.b}`);
  lines.push(JSON.stringify(groups));
  lines.push(JSON.stringify(groups ?? {}));
  return lines.join("\n");
}

console.log(run());
