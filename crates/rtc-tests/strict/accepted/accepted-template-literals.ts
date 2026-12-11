// milestone: M0
type Greeting = `hello ${string}`;

function tag(strings: TemplateStringsArray, ...values: number[]): string {
  return strings.raw.map((s, i) => `${s}${i < values.length ? `[${values[i] ?? 0}]` : ""}`).join("");
}

function main(): void {
  const name = "ada";
  const greeting: Greeting = `hello ${name}`;
  console.log(greeting);
  console.log(`${1 + 2} and ${name.toUpperCase()} and ${[1, 2].length}`);
  console.log(`multi
line`);
  console.log(tag`a${1}b${2}c`);
}

main();
