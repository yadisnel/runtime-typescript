// `RegExp`: what it is made of, the flags, `test`, `lastIndex` and the members of `String` that give texts or places.
function tried(make: () => unknown): string {
  try {
    make();
    return "made";
  } catch (error) {
    return error instanceof SyntaxError ? "SyntaxError" : error instanceof TypeError ? "TypeError" : "other";
  }
}

function flagsOf(re: RegExp): string {
  const all = [re.hasIndices, re.global, re.ignoreCase, re.multiline, re.dotAll, re.unicode, re.unicodeSets, re.sticky];
  return `${re.flags} ${all.map((flag) => (flag ? 1 : 0)).join("")}`;
}

export function run(): string {
  const out: string[] = [];
  out.push(flagsOf(/a/), flagsOf(/a/ysmig), flagsOf(new RegExp("a", "ud")), flagsOf(/a/v));
  out.push(`${/a\/b/g} ${new RegExp("a/b\n")} ${new RegExp("")} ${/x/.source} ${String(new RegExp("[/]", "g"))}`);
  const copy = new RegExp(/a+/gi);
  out.push(`${copy} ${new RegExp(copy, "m")} ${new RegExp(copy, "")}`);
  out.push(tried(() => new RegExp("(")), tried(() => new RegExp("a", "gg")), tried(() => new RegExp("a", "uv")));
  const each = /a/g;
  const seen: string[] = [];
  while (each.test("banana")) {
    seen.push(`${each.lastIndex}`);
  }
  out.push(`${seen.join(" ")} ${each.lastIndex}`);
  const sticky = /b/y;
  out.push(`${sticky.test("ab")} ${sticky.lastIndex}`);
  sticky.lastIndex = 1;
  out.push(`${sticky.test("ab")} ${sticky.lastIndex}`);
  const plain = /a/;
  plain.lastIndex = 9;
  out.push(`${plain.test("a")} ${plain.lastIndex}`);
  each.lastIndex = 99;
  out.push(`${each.test("aaa")} ${each.lastIndex}`);
  out.push(RegExp.escape("a.b*c (1)"), `${new RegExp(RegExp.escape("1+1"), "u").test("1+1=2")}`);
  out.push("2026-12-23".replace(/(\d+)-(\d+)/, "$2/$1"), "a-b-c".replace(/-/g, "+"), "aXbX".replaceAll(/x/gi, "[$&]"));
  out.push("a1b22".replace(/(?<n>\d+)/g, "<$<n>>"));
  sticky.lastIndex = 1;
  out.push("bbb".replace(sticky, "x"), `${sticky.lastIndex}`, "bbab".replace(/b/gy, "x"));
  out.push(tried(() => "a".replaceAll(/a/, "b")));
  out.push(`${"hello".search(/l/)} ${"hello".search(/z/g)} ${"ab".search(/b/y)}`);
  out.push("a, b ,c".split(/\s*,\s*/).join("|"), "a1b2c".split(/(\d)/).join("|"), "a1b2c".split(/\d/, 2).join("|"));
  out.push("abc".split(/(?:)/u).join("|"), `${"".split(/a/).length} ${"".split(/(?:)/).length}`);
  const by = (text: string, pattern: string | RegExp) => text.split(pattern).join("|") + text.replace(pattern, "-");
  out.push(by("a.b.c", "."), by("a.b.c", /[ab]/));
  out.push(`${/[^a]/.test("é")} ${/^.$/u.test("😀")} ${/^.$/.test("😀")}`);
  return out.join("\n");
}
