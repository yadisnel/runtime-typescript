// Functions that keep their rest parameter, called through types that have none there or have it elsewhere.
class Kept {
  texts: string[] = [];
}

const kept = new Kept();

function keep(...texts: string[]): number {
  kept.texts = texts;
  return texts.length;
}

function* counted(first: string, ...texts: string[]): Generator<string, number> {
  yield first;
  yield* texts;
  return texts.length;
}

async function later(...texts: string[]): Promise<string> {
  await Promise.resolve();
  return texts.join("+");
}

class Base {
  texts: string[];

  constructor(...texts: string[]) {
    this.texts = texts;
  }

  add(first: string, second: string): number {
    this.texts.push(first, second);
    return this.texts.length;
  }
}

class Derived extends Base {
  override add(...texts: string[]): number {
    this.texts = texts;
    return texts.length;
  }
}

function joined(first: string): string;
function joined(first: string, second: string): string;
function joined(...texts: string[]): string {
  kept.texts = texts;
  return texts.join("/");
}

type OneByOne = (first: string, second: string) => number;
type Together = (first: string, ...others: string[]) => number;

function shown(steps: Generator<string, number>): string {
  const out: string[] = [];
  let step = steps.next();
  while (step.done !== true) {
    out.push(step.value);
    step = steps.next();
  }
  return `${out.join(",")}:${step.value}`;
}

function texts(count: number): string {
  return `${count} ${kept.texts.join(",")}`;
}

export async function run(): Promise<string> {
  const made = (name: string): string => `${name}${kept.texts.length}`;
  const oneByOne: OneByOne = keep;
  const together: Together = keep;
  const out = [texts(oneByOne(made("a"), made("b"))), texts(together(made("c"), made("d"), made("e")))];
  const chained: OneByOne = together;
  out.push(texts(chained(made("f"), made("g"))));
  const steps: (first: string, second: string, third: string) => Generator<string, number> = counted;
  out.push(shown(steps(made("h"), made("i"), made("j"))));
  const waits: (first: string, second: string) => Promise<string> = later;
  const pending = waits(made("k"), made("l"));
  const base: Base = new Derived(made("m"));
  out.push(`${base.texts.join(",")} ${base.add(made("n"), made("o"))} ${base.texts.join(",")}`);
  out.push(joined(made("p")), joined(made("q"), made("r")), kept.texts.join(","));
  out.push(await pending);
  return out.join("\n");
}
