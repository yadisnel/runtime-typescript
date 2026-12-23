export function run(): string {
  const wide = "\u00a0\ufeff\u2028 a b \t\n\u3000";
  const lone = "a\ud800b\udc00\ud83d\ude00";
  const object: { toString(): string; valueOf(): string } = "seen";
  return [
    "abc".toString(), "straße ŉ İ ﬁ".toUpperCase(), "".toUpperCase(), "ὈΔΥΣΣΕΎΣ".toLowerCase(), lone.toWellFormed().length,
    lone.isWellFormed(), lone.toWellFormed().isWellFormed(), JSON.stringify(lone.toWellFormed()),
    `[${wide.trim()}]`, wide.trimStart().length, wide.trimEnd().length, "x".valueOf(), "x".valueOf() === "x",
    `${object}`, object.toString(), object.valueOf(), ["b", "a"].map((s) => s.toUpperCase()).join(""),
    "maybe".trim?.(), "a".concat("b", "c"), String.raw`a\n${1}`, String.fromCodePoint(128512).codePointAt(0),
  ].join("|");
}
