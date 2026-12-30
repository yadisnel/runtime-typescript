// What `JSON.stringify` writes with an indent, a list of names and a function, and the texts that `JSON.parse` refuses.

const REFUSED = ["", " ", "{", "[1,]", "{\"a\":1,}", "01", "1.", ".5", "+1", "'a'", "\"\n\"", "\"\\x\"", "nul", "[1 2]", "NaN", "\"\\u12\"", "{a:1}", "1 1"];
const TAKEN = ["-0", "1e3", "1E-2", "\"\\u00e9\\ud83d\\ude00\\/\"", " [ ] ", "{\"a\":{\"a\":[null,true]}}", "123456789012345678901", "\"\\ud800\""];

interface Item {
  id: number;
  name?: string | undefined;
  tags: readonly (string | null)[];
  inner?: Item;
}

export function run(): string {
  const item: Item = { id: 1, name: undefined, tags: ["a\u2028\u0007\"\\", null], inner: { id: -0, name: "😀\ud83d", tags: [] } };
  const lines = [undefined, 0, 2, 20, "", "--", "abcdefghijklmnop"].map((indent) => JSON.stringify(item, null, indent));
  lines.push(JSON.stringify(item, ["id", "inner"]));
  lines.push(JSON.stringify([NaN, Infinity, 1e21, 1e-7, 0.1 + 0.2, true, null, undefined]));
  lines.push(JSON.stringify(new Map([[1, 2]])), JSON.stringify([new Date(0)]), JSON.stringify("\u007f\u0080\ud800\udc00"));
  for (const text of REFUSED) {
    try {
      lines.push(`${text} ${JSON.stringify(JSON.parse(text))}`);
    } catch (error) {
      lines.push(error instanceof SyntaxError ? "SyntaxError" : "another error");
    }
  }
  for (const text of TAKEN) {
    lines.push(JSON.stringify(JSON.parse(text)));
  }
  return lines.join("\n");
}

console.log(run());
