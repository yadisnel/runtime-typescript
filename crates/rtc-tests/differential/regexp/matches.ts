// Matches with groups, names, positions, flags, looking around, and the texts replaced.

const CASES: [RegExp, string][] = [
  [/(\d+)-(\d+)?/, "tel 12-"],
  [/(?<year>\d{4})-(?<month>\d\d)/, "on 2026-12-29"],
  [/(a+)+b/, "aaaac"],
  [/^\s*(.*?)\s*$/, "  trim me  "],
  [/(?<=\$)\d+(\.\d\d)?/, "cost $12.50"],
  [/(?<!\$)\b\d+/, "$1 22"],
  [/\bfoo(?!bar)/i, "foobar FOObaz"],
  [/([ab])\1/, "abba"],
  [/^.$/u, "😀"],
  [/^.$/, "😀"],
  [/\p{Lu}\p{Ll}+/u, "el Ñandú"],
  [/a.c/s, "a\nc"],
  [/^b$/m, "a\nb\nc"],
  [/[^\W_]+/, "__x9__"],
  [/(?:a|ab)(?:c|bcd)(d*)/, "abcd"],
  [/(z)((a+)?(b+)?(c))*/, "zaacbbbcac"],
  [/[\p{L}--[a-z]]/v, "abcÉ"],
];

function told([pattern, text]: [RegExp, string]): string {
  const match = pattern.exec(text);
  if (match === null) {
    return `${pattern}: none`;
  }
  const parts: string[] = [];
  for (let group = 0; group < match.length; group += 1) {
    parts.push(match[group] ?? "-");
  }
  const groups = JSON.stringify(match.groups ?? {});
  return `${pattern}: ${match.index} ${parts.join("|")} ${groups}`;
}

export function run(): string {
  const lines = CASES.map(told);
  const all = /(\w)(\d)?/g;
  const positions: number[] = [];
  while (all.exec("a1 b c3") !== null) {
    positions.push(all.lastIndex);
  }
  lines.push(positions.join());
  const sticky = /a/y;
  lines.push([sticky.test("ba"), sticky.lastIndex, sticky.test("aa"), sticky.test("aa"), sticky.test("aa")].join());
  lines.push([..."x1y22z".matchAll(/[a-z](?<n>\d*)/g)].map((m) => `${m.index}${m.groups?.n}`).join());
  lines.push("John Smith".replace(/(\w+)\s(\w+)/, "$2, $1 [$&] [$`] [$'] $$ $3"));
  lines.push("2026-12-29".replace(/(?<y>\d+)-(?<m>\d+)/, "$<m>/$<y>"));
  lines.push("aBc".replace(/[a-z]/g, (letter, at: number) => `${letter.toUpperCase()}${at}`));
  lines.push("a1b2c3".split(/\d/).join("|"), "a1b2c3".split(/(\d)/, 4).join("|"), "abc".split(/(?:)/u).join("|"));
  lines.push(`${"abcabc".search(/c/)} ${"abcabc".match(/b/g)?.length} ${"x".match(/y/g)}`);
  const made = new RegExp("a/b\n", "gimsuy");
  lines.push(`${made} ${made.flags} ${made.source} ${"aaa".replace(/a*?/g, "-")} ${"aaa".replace(/a*/g, "-")}`);
  return lines.join("\n");
}

console.log(run());
