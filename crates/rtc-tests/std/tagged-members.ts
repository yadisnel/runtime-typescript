// The texts of a tagged template given to generic functions: the members of the arrays and one of the program.
function same<T>(value: T): T {
  return value;
}
function tag(strings: TemplateStringsArray, ..._values: number[]): string {
  const again = same(strings);
  const raw = again.raw.map((text) => text.length);
  return `${strings.join("|")} ${strings.indexOf("b")} ${raw} ${again === strings} ${Object.isFrozen(strings.raw)}`;
}
export function run(): string {
  return tag`a\n${1}b`;
}
