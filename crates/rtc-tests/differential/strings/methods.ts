// The methods of a string with places out of its range, with empty texts and with characters of two units.

const TEXTS = ["", "a", "abcabc", "ñandú 😀 fin", "  \t trim\u00a0\ufeff\n", "a,b,,c,", "ǅ ß İ ﬁ"];
const PLACES = [-Infinity, -7, -1, -0, 0, 1.9, 3, 8, NaN, Infinity];

function quoted(text: string | undefined): string {
  return text === undefined ? "undefined" : JSON.stringify(text);
}

function attempt(run: () => string): string {
  try {
    return run();
  } catch (error) {
    return error instanceof Error ? error.name : "another error";
  }
}

export function run(): string {
  const lines: string[] = [];
  for (const text of TEXTS) {
    lines.push(`${quoted(text)} ${text.length} ${[...text].length}`);
    for (const from of PLACES) {
      const parts = [text.slice(from), text.slice(0, from), text.substring(from, 3), text.at(from), text.charAt(from)];
      lines.push(`${from}: ${parts.map(quoted).join(" ")} ${text.indexOf("a", from)} ${text.lastIndexOf("a", from)} ${text.codePointAt(from)}`);
    }
    lines.push([text.toUpperCase(), text.toLowerCase(), text.trim(), text.trimStart(), text.trimEnd()].map(quoted).join(" "));
    for (const limit of [undefined, 0, 2]) {
      lines.push(["", ",", "bc", " "].map((by) => JSON.stringify(text.split(by, limit))).join(" "));
    }
    lines.push(["", "a", "bc"].map((part) => `${text.startsWith(part)}${text.endsWith(part)}${text.includes(part, 1)}`).join(" "));
    lines.push([text.padStart(9, "xyz"), text.padEnd(9), text.padEnd(4, ""), text.repeat(2)].map(quoted).join(" "));
    lines.push([text.replace("a", "[$&$$$`$']"), text.replaceAll("b", (found) => found + found), text.replaceAll("", "-")].map(quoted).join(" "));
  }
  lines.push(attempt(() => "a".repeat(-1)), attempt(() => "a".repeat(Infinity)), attempt(() => "é".normalize("NFD").length.toString()));
  lines.push(["b", "a", "B", "é", "e", "10", "9"].sort().join(), ["é", "z", "e"].sort((a, b) => a.localeCompare(b)).join());
  lines.push(`${"\ud83d".isWellFormed()} ${quoted("\ud83dx".toWellFormed())} ${"a" < "B"} ${"😀" < "\uffff"}`);
  lines.push(String.fromCharCode(65, 0x10041, 97.9), String.fromCodePoint(128512, 65), String.raw`a\n${1 + 1}`);
  return lines.join("\n");
}

console.log(run());
