// The ends of the lines of a template: this file has `\r\n` and `\r` between them.
function written(texts: TemplateStringsArray): string {
  return JSON.stringify([texts[0], texts.raw[0]]);
}

export function run(): string {
  return [
    JSON.stringify(String.raw`a
bc\nd`),
    JSON.stringify(`a
bc`),
    written`a
bc`,
  ].join("\n");
}
