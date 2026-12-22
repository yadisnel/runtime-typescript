function show(value: string | undefined): string {
  return value === undefined ? "none" : `<${value}>`;
}

export function run(): string {
  const text = "The café costs 3€, \u{1F600} ok";
  let out = `${text.length} ${show(text[4])} ${text[19] === "\ud83d"} ${show(text[99])} ${show(text[1.5])}\n`;
  out += `${show(text.at(-2))} ${show(text.at(-99))} ${text.charAt(7)}|${text.charAt(-1)}| ${text.charCodeAt(7)} ${text.charCodeAt(99)}\n`;
  out += `${text.codePointAt(19)} ${text.codePointAt(20)} ${text.codePointAt(99)}\n`;
  out += `${text.indexOf("c")} ${text.indexOf("c", 5)} ${text.indexOf("zz")} ${text.indexOf("", 99)} ${text.lastIndexOf("c")}\n`;
  out += `${text.lastIndexOf("c", NaN)} ${text.lastIndexOf("c", 5)} ${text.includes("3€")} ${text.includes("The", 1)}\n`;
  out += `${text.startsWith("The")} ${text.startsWith("café", 4)} ${text.endsWith("ok")} ${text.endsWith("café", 8)}\n`;
  out += `${show(text.slice(4, 8))} ${show(text.slice(-2))} ${show(text.slice(8, 4))} ${show(text.substring(8, 4))} ${show(text.substring(-5, 3))}\n`;
  out += `${show("5".padStart(3, "0"))} ${show("5".padEnd(4))} ${show("abc".padStart(2))} ${show("ab".repeat(3))} ${show("ab".repeat(0))}\n`;
  out += `${show("  a b \t\n".trim())} ${show("  a ".trimStart())} ${show("  a ".trimEnd())}\n`;
  out += `${text.toUpperCase()} ${text.toLowerCase()} ${"Straße".toUpperCase()}\n`;
  out += `${"a-b-a".replace("a", "[$&$'$$]")} ${"a-b-a".replaceAll("a", "x")} ${"ab".replaceAll("", ".")}\n`;
  out += `${"a-b-a".replace("a", (found, at, whole) => `${found}${at}${whole}`)} ${"a-b-a".replaceAll("a", (found, at) => `${found}${at}`)}\n`;
  out += `${"ab".replaceAll("", (_, at) => `${at}`)} ${"ab".replace("z", () => "y")}\n`;
  let parts = "";
  for (const part of "a,b,,c".split(",")) {
    parts += show(part);
  }
  for (const part of "a,b,,c".split(",", 2)) {
    parts += show(part);
  }
  for (const part of "abc".split("")) {
    parts += show(part);
  }
  out += `${parts} ${"a,b".split(",", -1).length}\n`;
  let symbols = "";
  for (const symbol of "a\u{1F600}é") {
    symbols += show(symbol);
  }
  out += `${symbols} ${"a".concat("b", "c")} ${String.fromCharCode(72, 105, 0xd83d, 0xde00, 65601)} ${String.fromCodePoint(128512, 33)}\n`;
  out += `${"\ud83d".isWellFormed()} ${text.isWellFormed()} ${"a\ud83d".toWellFormed() === "a\ufffd"} ${text.toString() === text.valueOf()}\n`;
  const missing: string | undefined = text.length > 5 ? undefined : "x";
  out += `${missing?.trim().length} ${(text.length > 5 ? "yes" : "no").toUpperCase()}`;
  return out;
}
