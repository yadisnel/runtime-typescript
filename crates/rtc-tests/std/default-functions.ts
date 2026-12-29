// 009 FR-001: a function given where the one of the default has fewer parameters, and what a spread takes from an object
// whose property has a type that others of the same name do not have.
type Turn = (text: string, count: number) => void;

const lines: string[] = [];

function byDefault(turn: Turn = () => lines.push("default")): void {
  turn("a", 1);
}

function byNullish(turn: Turn | undefined): void {
  const chosen = turn ?? (() => lines.push("nullish"));
  chosen("b", 2);
}

function byField({ turn = () => lines.push("field") }: { turn?: Turn }): void {
  turn("c", 3);
}

async function later(turn: Turn = () => {}): Promise<void> {
  await Promise.resolve();
  turn("d", 4);
}

interface Answer {
  aud: string | string[];
}

interface Extra {
  aud?: string[] | number[];
  exp?: number | string;
}

function joined(extra: Extra): string {
  return JSON.stringify({ sub: "7", ...extra });
}

export async function run(): Promise<string> {
  const turn: Turn = (text, count) => lines.push(`${text}${count}`);
  byDefault();
  byDefault(turn);
  byNullish(undefined);
  byNullish(turn);
  byField({});
  byField({ turn });
  await later(turn);
  await later((text) => lines.push(text));
  const answer: Answer = { aud: "me" };
  lines.push(JSON.stringify(answer));
  for (const extra of [{ aud: ["you"] }, { aud: [1] }, { exp: 5 }, { exp: "soon" }, {}] as Extra[]) {
    lines.push(joined(extra));
  }
  return lines.join("\n");
}
