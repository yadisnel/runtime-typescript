// Writes the results of the string methods of 010 T021 with the reference engine, one per line:
// operation <tab> arguments separated by spaces <tab> result.
// A string is `s` and its UTF-16 units in hex; an array of strings has a comma after each one; an error is its name.
// Run with the pinned Node.js: node tests/data/strings.mjs > tests/data/strings.tsv
let state = 0x2545f491;
const below = (n) => {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % n;
};
const pick = (list) => list[below(list.length)];
const unit = (u) => u.toString(16).padStart(4, "0");
const show = (v) => {
  if (typeof v === "string") return "s" + Array.from({ length: v.length }, (_, i) => unit(v.charCodeAt(i))).join("");
  if (Array.isArray(v)) return v.map((s) => show(s) + ",").join("");
  if (typeof v === "boolean") return v ? "1" : "0";
  return v === undefined ? "undefined" : String(v);
};
const pieces = ["a", "b", "ab", " ", "é", "｡", "😀", "\ud83d", "\ude00", "Σ", "ς", "ß", "İ", "$", "$$", "$&", "$`", "$'", "\ufeff",
  "\u0085", "\u2028", "\u3000", "\n", "ŉ", "ǅ", "'", "."];
const small = ["a", "b", "ab", "😀", "\ud83d", "\ude00", "é"];
const text = (from, max) => Array.from({ length: below(max + 1) }, () => pick(from)).join("");
const lines = [];
const add = (op, args, run) => {
  let result;
  try {
    result = show(run());
  } catch (error) {
    result = error.name;
  }
  lines.push(`${op}\t${args.map(show).join(" ")}\t${result}`);
};
for (let round = 0; round < 200; round += 1) {
  // Long texts of a few pieces have many matches and need the index of UTF-16 positions.
  const from = round % 2 === 0 ? pieces : small;
  const s = text(from, pick([3, 10, 10, 10, 10, 10, 10, 90]));
  const t = text(from, 2);
  const u = text(from, 2);
  const at = () => below(s.length + 5) - 2;
  const [i, j] = [at(), at()];
  add("length", [s], () => s.length);
  add("equals", [t, u], () => t === u);
  add("symbols", [s], () => [...s]);
  add("charAt", [s, i], () => s.charAt(i));
  add("charCodeAt", [s, i], () => s.charCodeAt(i));
  add("codePointAt", [s, i], () => s.codePointAt(i));
  add("slice", [s, i, j], () => s.slice(i, j));
  add("slice", [s, -i, -j], () => s.slice(-i, -j));
  add("substring", [s, i, j], () => s.substring(i, j));
  for (const search of [t, s.slice(i, i + 2)]) {
    add("indexOf", [s, search, j], () => s.indexOf(search, j));
    add("lastIndexOf", [s, search, j], () => s.lastIndexOf(search, j));
    add("startsWith", [s, search, i], () => s.startsWith(search, i));
    add("endsWith", [s, search, j], () => s.endsWith(search, j));
    add("replace", [s, search, u], () => s.replace(search, u));
    add("replaceAll", [s, search, u], () => s.replaceAll(search, u));
    const limit = below(6) - 1;
    add("split", [s, search, limit], () => s.split(search, limit));
  }
  const count = below(6) - 1;
  add("repeat", [t, count], () => t.repeat(count));
  const length = below(14) - 1;
  add("padStart", [t, length, u], () => t.padStart(length, u));
  add("padEnd", [t, length, u], () => t.padEnd(length, u));
  add("trim", [s], () => s.trim());
  add("trimStart", [s], () => s.trimStart());
  add("trimEnd", [s], () => s.trimEnd());
  add("toLowerCase", [s], () => s.toLowerCase());
  add("toUpperCase", [s], () => s.toUpperCase());
  add("isWellFormed", [s], () => s.isWellFormed());
  add("toWellFormed", [s], () => s.toWellFormed());
  add("join", [t, u, s], () => [t, u, t].join(s));
  add("append", [t, u, s], () => t + u + s);
}
for (const point of [-1, 0, 65, 0x7f, 0x80, 0xd83d, 0xffff, 0x1f600, 0x10ffff, 0x110000]) {
  add("fromCodePoint", [point], () => String.fromCodePoint(point));
}
process.stdout.write(lines.join("\n") + "\n");
