// The tags a template may have: a rest parameter that also takes the texts, a member, a call, and `String.raw`.
function count(...all: (TemplateStringsArray | number)[]): number {
  return all.length;
}

function prefixed(prefix: string): (texts: TemplateStringsArray, ...values: string[]) => string {
  return (texts, ...values) => prefix + texts.raw.length + values.length;
}

const tags = {
  sum(texts: TemplateStringsArray, a: number, b: number = 10): number {
    return texts.length + a + b;
  },
};

function identity(texts: TemplateStringsArray): TemplateStringsArray {
  return texts;
}

export function run(): string {
  const out = `${count`a${1}b${2}`} ${prefixed("p")`${"x"}-${"y"}`} ${tags.sum`${1}`} ${tags.sum`${1}${2}`}`;
  const raw = String.raw`a\n${out.length}\t`;
  const texts = identity`l\n`;
  let each = "";
  for (const text of identity`only`) each += text;
  return `${out} ${raw} ${texts[0]!.length} ${texts.raw[0]!.length} ${each}`;
}
