// The function of `replace` and `replaceAll` gets the match, its groups, its place, the whole text and, for a pattern with
// names, the object of its groups.
function shown(match: string, ...rest: unknown[]): string {
  return `[${JSON.stringify([match, ...rest])}]`;
}

export function run(): string {
  const out: string[] = [];
  out.push("a-b".replace(/(?<left>\w)-(?<right>\w)/, shown));
  out.push("a1b2".replaceAll(/(?<letter>[a-z])(\d)/g, shown));
  out.push("ab".replace(/(a)|(?<other>b)/g, shown));
  out.push("ab".replace(/b/, shown));
  return out.join("\n");
}
