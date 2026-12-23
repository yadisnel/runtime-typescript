// Overloads that return promises.
type Shown = string | number | boolean | undefined;
const lines: string[] = [];

function show(...values: Shown[]): void {
  lines.push(values.map((value) => `${value}`).join(" "));
}

async function load(id: number): Promise<string>;
async function load(name: string): Promise<number>;
async function load(key: number | string): Promise<string | number> {
  await undefined;
  return typeof key === "number" ? `x${key}` : key.length;
}

function ask(now: true): number;
function ask(now: false): Promise<number>;
function ask(now: boolean): number | Promise<number> {
  return now ? 1 : Promise.resolve(2);
}

export async function run(): Promise<string> {
  show((await load(3)).length, (await load("four")) / 2);
  show(ask(true) + 1, (await ask(false)) + 1);
  void load(2).then((text) => {
    show(text.length);
  });
  return lines.join(" | ");
}
