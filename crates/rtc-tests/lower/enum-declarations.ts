// Enums declared twice, exported, in a function with a computed member, and as the type of a field and of a key.
export enum Color {
  Red = "r",
  Green = "g",
}

enum Step {
  One = 1,
  Two,
}

enum Step {
  Three = Step.One + Step.Two,
  Again = 1,
}

function twice(n: number): number {
  return n * 2;
}

function local(n: number): string {
  enum Local {
    First = twice(n),
    Second = First + 1,
    Fixed = 3,
  }
  return `${Local.First} ${Local.Second} ${Local.Fixed} ${Local[n * 2]} ${Local[3]}`;
}

interface Pen {
  color: Color;
  step: Step;
}

const widths: { [key in Color]: number } = { [Color.Red]: 1, [Color.Green]: 2 };

function read(of: typeof Step, at: number): string {
  return of[at] ?? "nothing";
}

export function run(): string {
  const pen: Pen = { color: Color.Green, step: Step.Three };
  let out = `${pen.color} ${pen.step} ${widths[pen.color]} ${pen.color === Color.Red}`;
  out += ` ${local(4)} ${local(1)}`;
  for (const step of [1, 2, 3, 4, 1.5]) out += ` ${read(Step, step)}`;
  let all = 0;
  for (const step of [Step.One, Step.Two]) all |= step;
  return `${out} ${all} ${Object.keys(Step).join()} ${Object.values(Color).length}`;
}
