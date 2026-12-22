function order(a: string, b: string): string {
  return `${a < b} ${a <= b} ${a > b} ${a >= b} ${a === b} ${a !== b}`;
}

function label(value: string | number | boolean | null | undefined): string {
  return "<" + value + ">";
}

export function run(): string {
  const empty = ``;
  return `${order("a", "b")}|${order("｡", "\u{1F600}")}|${label("x")}${label(1.5)}${label(true)}${label(null)}${label(undefined)}|${empty}é\n`;
}
