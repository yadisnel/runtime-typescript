// milestone: M1
// Groups, the flags, and a pattern that is only known at run time.
const date = /(?<year>\d{4})-(?<month>\d\d)/u.exec("on 2026-12-22");
console.log(date?.index, date?.groups?.["year"], date?.groups?.["month"], date?.[0]);
const each = /(\w)(\d)?/g;
console.log([..."a1 b c3".matchAll(each)].map((m) => `${m[1]}${m[2] ?? "-"}`).join(" "), each.lastIndex);
const sticky = /b/y;
sticky.lastIndex = 1;
console.log(sticky.test("ab"), sticky.lastIndex, sticky.test("ab"), sticky.lastIndex);
console.log(/^\p{Lu}+$/v.test("ÀÉ"), /(?<=\$)\d+/.exec("cost $42")?.[0], /a.c/s.test("a\nc"));
console.log(new RegExp(RegExp.escape("a.b*"), "i").test("xA.B*"), String(new RegExp("/", "gu")));
for (const pattern of ["(", "[b-a]", "a**", "(?<n>a)(?<n>b)"]) {
  try {
    console.log(new RegExp(pattern, "u").source);
  } catch (e) {
    console.log(e instanceof SyntaxError);
  }
}
