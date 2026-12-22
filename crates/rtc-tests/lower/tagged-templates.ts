// A tagged template calls its tag with the texts, the same array at every run of the expression, and the values.
const seen: TemplateStringsArray[] = [];

function tag(texts: TemplateStringsArray, ...values: number[]): string {
  let out = "";
  for (let i = 0; i < texts.length; i++) {
    out += `[${texts[i]}|${texts.raw[i]}]`;
    if (i < values.length) out += values[i];
  }
  return out;
}

function keep(texts: TemplateStringsArray): boolean {
  seen.push(texts);
  return seen[0] === texts;
}

function first<T>(texts: TemplateStringsArray, value: T): T {
  return value;
}

class Tagger {
  constructor(private name: string) {}
  tag(texts: TemplateStringsArray, value: number): string {
    return `${this.name}${texts[0]}${value}${texts[1]}`;
  }
}

export function run(): string {
  let out = `${tag`a${1}b\n${2}c`} ${tag``}`;
  for (let i = 0; i < 2; i++) out += ` ${keep`same`}`;
  out += ` ${keep`same`}`;
  const tagger = new Tagger("p");
  const arrow = (texts: TemplateStringsArray, value: string) => texts.raw.length + value;
  return `${out};${tagger.tag`x${4}y`} ${first`${"s"}`} ${first`${3}`} ${arrow`${"v"}`}`;
}
