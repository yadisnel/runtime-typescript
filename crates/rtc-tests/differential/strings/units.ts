// Positions, searches and cuts of a text by UTF-16 units, with characters of one to four bytes.

const TEXTS = ["", "a", "hello world", "año", "€uro", "a😀b", "\ud83d", "\ude00\ud83d", "ﬁ İ ß", "e\u0301"];

function shown(text: string): string {
  return JSON.stringify(text);
}

function cuts(text: string): string {
  const out: string[] = [];
  for (const [from, to] of [[0, 1], [1, 2], [-2, -1], [2, 1], [0, 100]] as const) {
    out.push(shown(text.slice(from, to)), shown(text.substring(from, to)));
  }
  return out.join(" ");
}

function members(text: string): string {
  const points = [...text].map((letter) => letter.codePointAt(0)?.toString(16));
  const units = Array.from({ length: text.length }, (_, index) => text.charCodeAt(index).toString(16));
  return `${text.length} ${points.join()} ${units.join()} ${shown(text.at(-1) ?? "none")} ${text.isWellFormed()}`;
}

function changed(text: string): string {
  const all = [text.toUpperCase(), text.toLowerCase(), text.normalize("NFD"), text.toWellFormed()];
  return [...all, text.padStart(5, "ab"), text.padEnd(5, "€"), text.repeat(2)].map(shown).join(" ");
}

function searches(text: string): string {
  const out: (string | number | boolean)[] = [];
  for (const part of ["", "a", "o", "😀", "\ude00", "world"]) {
    out.push(text.indexOf(part), text.lastIndexOf(part), text.indexOf(part, 3), text.includes(part));
    out.push(text.startsWith(part), text.endsWith(part), text.split(part).length);
  }
  return out.join();
}

export function run(): string {
  const lines: string[] = [];
  for (const text of TEXTS) {
    lines.push(members(text), cuts(text), changed(text), searches(text));
  }
  const ordered = [...TEXTS, "B", "b", "ä", "z"].sort();
  lines.push(ordered.map(shown).join(" "));
  lines.push(TEXTS.map((text) => TEXTS.map((other) => text < other ? "<" : text === other ? "=" : ">").join("")).join(" "));
  lines.push(shown("a-b-c".replace("-", "$&$&")), shown("a-b-c".replaceAll("-", (match) => `[${match}]`)));
  lines.push(shown("\t x \n\u00a0\ufeff".trim()), shown(" x ".trimStart()), shown(" x ".trimEnd()));
  lines.push("a,b,,c".split(",").join("|"), "a,b,,c".split(",", 2).join("|"), String("x".localeCompare("y")));
  return lines.join("\n");
}

console.log(run());
