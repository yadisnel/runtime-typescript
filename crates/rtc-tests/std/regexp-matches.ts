// What a pattern finds: `exec`, `match` and `matchAll`, whose results are lists with more properties.
function shown(match: RegExpExecArray | RegExpMatchArray | null): string {
  if (match === null) {
    return "null";
  }
  const groups = match.groups === undefined ? "-" : JSON.stringify(match.groups);
  return `${match.length} ${match.index} ${match.input} ${JSON.stringify(match)} ${groups}`;
}

export function run(): string {
  const out: string[] = [];
  const date = /(?<year>\d{4})-(?<month>\d\d)/.exec("on 2026-12-22");
  out.push(shown(date), `${date?.groups?.["year"]} ${date?.[2]} ${date?.index}`);
  out.push(shown(/(a)|(b)/.exec("b")), shown(/x/.exec("b")), shown("b".match("b")));
  const each = /a(\d)?/g;
  let match = each.exec("a1 a a3");
  while (match !== null) {
    const { index, 0: whole, 1: digit } = match;
    out.push(`${index} ${whole} ${digit} ${each.lastIndex}`);
    match = each.exec("a1 a a3");
  }
  out.push(`${each.lastIndex}`);
  const all = "a1 a a3".match(each);
  out.push(`${all?.join("|")} ${all?.length} ${all?.index} ${all?.input} ${all?.groups}`, shown("b".match(each)));
  each.lastIndex = 1;
  const rest = "a1 a a3".matchAll(each);
  out.push([...rest].map((m) => `${m.index}:${m[1] ?? "-"}`).join(" "), `${each.lastIndex}`);
  for (const [whole, digit = "none"] of "a1 a".matchAll(each)) {
    out.push(`${whole} ${digit}`);
  }
  const places = /(?<first>b)(c)?/d.exec("abd");
  out.push(`${JSON.stringify(places?.indices)} ${JSON.stringify(places?.indices?.groups)} ${date?.indices}`);
  out.push(shown(/(?:(?<n>a)|(?<n>b))(?<other>c)?/.exec("b")));
  out.push(`${[..."aab".matchAll(/(?:)/g)].map((m) => m.index).join("")}`, `${"\u{1F600}".match(/(?:)/gu)?.length}`);
  const [, name, value] = /(\w+)=(\w+)/.exec("key=value") ?? [];
  out.push(`${name} ${value}`);
  const copy = "x-y".match(/(\w)-(\w)/)?.slice(1).map((part) => part.toUpperCase());
  out.push(`${copy?.join("+")} ${Array.isArray(date)} ${date?.includes("12")}`);
  return out.join("\n");
}
