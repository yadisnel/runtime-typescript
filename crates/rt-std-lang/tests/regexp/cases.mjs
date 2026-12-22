// Writes what Node gives for each case of the test `regexp`: `node cases.mjs > node.tsv`.
//
// The columns are the member, the pattern, the flags, the text, its argument and the result, in which a place is
// `start-end`, a group that took no part is `_` and a piece that is no string is `_`. With a number as the first
// argument of the command, that many cases made at random from a fixed seed take the place of the written ones.

const WRITTEN = [
  ["a", "abcabc"], ["(b)(x)?", "abc"], ["", "ab"], ["^", "a\nb"], ["$", "a\nb"], [".", "\n\r\u2028a"],
  ["(a+)+b", "aaab"], ["(?<year>\\d{4})-(?<month>\\d\\d)", "on 2026-12 and 2027-01"],
  ["(?:(?<x>a)|(?<x>b))c", "acbc"], ["(?<=\\$)\\d+", "a $42 43"], ["(?<!\\$)\\b\\d+", "$42 43"],
  ["(?=(a))a\\1?", "aab"], ["(a*)*", "b"], ["(z)((a+)?(b+)?(c))*", "zaacbbbcac"], ["[^]", "\n"], ["[]", "a"],
  ["\\bfoo\\b", "a foo, food"], ["\\w+", "h\u00e9llo w\u00f6rld"], ["\\s", "a\u00a0b\ufeffc"], ["[/\\]]+", "a/]b"],
  ["\u{1F600}", "a\u{1F600}b"], ["\u{1F600}+", "\u{1F600}\u{1F600}"], ["[\u{1F600}]", "\u{1F600}"],
  [".", "\u{1F600}"], ["^.$", "\u{1F600}"], ["\\ud83d", "\u{1F600}"], ["\\ude00", "\u{1F600}\ude00"],
  ["\\u{1F600}", "\u{1F600}"], ["\\p{Lu}", "aB\u00c9"], ["\\P{Lu}", "AbC"], ["[\\p{L}--[a-z]]", "abC"],
  ["[a-z&&[aeiou]]", "xe"], ["\\p{RGI_Emoji}", "\u{1F468}\u200d\u{1F469}"], ["\u017f", "sS\u017f"],
  ["\u212a", "kK\u212a"], ["stra\u00dfe", "STRA\u1e9eE"], ["\u03c3", "\u03a3\u03c2"], ["[^x]", "X"],
  ["(?i:a)b", "Ab AB"], ["(?<\u{1D49C}>.)", "q"], ["(?<$\u00e9_>.)", "q"], ["\\k<n>(?<n>a)", "a"], ["\\0", "\0"],
  ["\\cA", "\u0001"], ["\\x41\\u0042", "AB"], ["a{2,3}?", "aaaa"], ["a{0}", "a"], ["(a)|b", "ba"], ["\\d{2}|\\d", "123"],
  ["(", "a"], [")", "a"], ["[", "a"], ["a**", "a"], ["\\", "a"], ["(?<n>a)(?<n>b)", "ab"], ["a{2,1}", "a"],
  ["\\u{110000}", "a"], ["\\p{Nope}", "a"], ["[b-a]", "a"], ["(?<1>a)", "a"], ["\\2(a)", "a"], ["{", "{"], ["]", "]"],
  ["a", ""], ["", ""], ["$^", ""], ["\ud83d", "\u{1F600}"], ["\ud83d", "\ud83da"], ["(?:)", "\u{1F600}b"],
  [",", "a,b,,c,"], ["(,)", "a,b"], ["(-)|,", "a,b-c"], ["\\s*", "a b  c"], ["<(\\/)?([^<>]+)>", "A<B>b</B>c<x>"],
];

const FLAGS = ["", "g", "i", "u", "gu", "iu", "v", "gv", "iv", "y", "gy", "uy", "m", "gm", "s", "gs", "dgimsuy"];
const REPLACEMENTS = [
  "", "x", "$", "$$", "[$&]", "$`|$'", "$0$1$01$10$2$02", "$<x>$<year>$<nope>$<", "$<\u{1D49C}>", "\u00e9$1", "\ud83d$1\ude00",
];

// What the patterns, the texts and the replacements at random are made of.
const ATOMS = [
  "a", "b", "B", "\\w", "\\W", "\\d", "\\s", "\\S", ".", "[ab]", "[^a]", "[a-c\\d]", "\\b", "\\B", "^", "$", "\u00e9", "\u00c9",
  "\u{1F600}", "[\u{1F600}b]", "[^\u{1F600}]", "\\ud83d", "\\ude00", "\\1", "\\2", "\\k<n>", "|", "|", "\\p{L}", "\\u{1F601}", "/", "\\-",
];
const OPENINGS = ["(", "(", "(?:", "(?=", "(?!", "(?<=", "(?<!", "(?<n>", "(?i:", "(?-i:"];
const REPEATS = ["", "", "", "*", "+", "?", "*?", "+?", "{2}", "{0,2}", "{1,}?"];
const CHARACTERS = [..."aabbBAcC01 _-/\n\u00e9\u00c9\u{1F600}\u{1F601}\u017f\u212ak", "\ud83d", "\ude00"];

function generator(seed) {
  let state = seed;
  const below = (n) => {
    state = (Math.imul(state, 1103515245) + 12345) >>> 0;
    return (state >>> 8) % n;
  };
  const one = (list) => list[below(list.length)];
  const pattern = (depth) => {
    let text = "";
    for (let i = below(4) + 1; i > 0; i -= 1) {
      const group = depth > 0 && below(3) === 0;
      text += (group ? `${one(OPENINGS)}${pattern(depth - 1)})` : one(ATOMS)) + one(REPEATS);
    }
    return text;
  };
  const text = (length) => Array.from({ length: below(length) }, () => one(CHARACTERS)).join("");
  return { below, one, pattern, text };
}

const escaped = (text) =>
  Array.from({ length: text.length }, (_, i) => text[i])
    .map((c) => (c >= " " && c <= "~" && c !== "\\" ? c : `\\u${c.charCodeAt(0).toString(16).padStart(4, "0")}`))
    .join("");
const row = (...columns) => console.log(columns.map((column) => escaped(String(column))).join("\t"));
const places = (match) => match.indices.map((place) => (place ? place.join("-") : "_")).join(" ");
const withIndices = (flags) => (flags.includes("d") ? flags : `d${flags}`);

function write(source, flags, text, at, replacement, limit) {
  let pattern;
  try {
    pattern = new RegExp(source, withIndices(flags));
  } catch {
    row("invalid", source, flags, "", "", "");
    return;
  }
  const isStateful = pattern.global || pattern.sticky;
  pattern.lastIndex = at;
  const match = pattern.exec(text);
  row("exec", source, flags, text, isStateful ? at : 0, match ? places(match) : "null");
  pattern.lastIndex = 0;
  const all = pattern.global ? [...text.matchAll(pattern)] : [pattern.exec(text)].filter((found) => found !== null);
  row("matches", source, flags, text, "", all.map(places).join(","));
  pattern.lastIndex = 0;
  row("replace", source, flags, text, replacement, text.replace(pattern, replacement));
  const pieces = text.split(pattern, limit).map((piece) => (piece === undefined ? "_" : `=${piece}`));
  row("split", source, flags, text, limit, pieces.join("|"));
}

const count = Number(process.argv[2] ?? 0);
if (count === 0) {
  let turn = 0;
  for (const [source, text] of WRITTEN) {
    for (const flags of FLAGS) {
      write(source, flags, text, turn % 4, REPLACEMENTS[turn % REPLACEMENTS.length], turn % 5 === 0 ? 2 : 100);
      turn += 1;
    }
  }
} else {
  const { below, one, pattern, text } = generator(Number(process.argv[3] ?? 1));
  for (let i = 0; i < count; i += 1) {
    write(pattern(2), one(FLAGS), text(12), below(6), one(REPLACEMENTS), one([1, 3, 100]));
  }
}
