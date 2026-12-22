export function run(): string {
  const text = "año";
  let out = "";
  for (const symbol of text) {
    if (symbol === "ñ") {
      continue;
    }
    out += `[${symbol}]`;
  }
  for (const symbol of text) {
    out += symbol;
    break;
  }
  return `${out} ${text.length} ${text[1]} ${text[3]} ${text[0.5]}`;
}
