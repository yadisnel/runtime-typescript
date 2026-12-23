import { dedent, indent, levenshtein, shorten, similarity, wrap } from "rt:text";

export function run(): string {
  const text = "The quick brown fox jumps over the lazy dog.";
  return [
    `${shorten("short", 5)} ${shorten("shorter", 5)} ${shorten("👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧", 2)} ${shorten("shorter", 5, "...")}`,
    `[${shorten("shorter", 0)}] [${shorten("shorter", 2, "...")}]`,
    wrap(text, 16),
    wrap(text, 16, { indent: "> " }),
    wrap("a  b\n\nextraordinarily c", 6),
    wrap("a\n\nextraordinarily c", 6, { breakWords: true }),
    wrap("日本 日本 日本", 9),
    dedent("    one\n      two\n   \n    three"),
    dedent("\tone\n  two"),
    indent("one\n\ntwo", "  "),
    [["kitten", "sitting"], ["", "abc"], ["abc", ""], ["same", "same"], ["año", "ano"], ["😀a", "a"]]
      .map((pair) => `${levenshtein(pair[0] ?? "", pair[1] ?? "")}`).join(" "),
    [["MARTHA", "MARHTA"], ["DIXON", "DICKSONX"], ["DWAYNE", "DUANE"], ["", ""], ["", "a"], ["a", "b"], ["a", "a"]]
      .map((pair) => similarity(pair[0] ?? "", pair[1] ?? "").toFixed(4)).join(" "),
  ].join("\n--\n");
}
