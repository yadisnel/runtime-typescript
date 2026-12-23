// An implementation that returns what its overload does not say throws; in Node, whatever reads the value goes wrong.
type Shown = string | number | boolean | undefined;
const lines: string[] = [];

function show(...values: Shown[]): void {
  lines.push(values.map((value) => `${value}`).join(" "));
}

function pick(kind: "text"): string;
function pick(kind: "size"): number;
function pick(kind: "text" | "size"): string | number {
  return kind === "text" ? 5 : 6;
}

class Reader {
  read(kind: "text"): string;
  read(kind: "size"): number;
  read(_kind: "text" | "size"): string | number {
    return "always";
  }
}

function later(kind: "text"): Promise<string>;
function later(kind: "size"): Promise<number>;
function later(_kind: "text" | "size"): Promise<string | number> {
  return Promise.resolve<string | number>(1);
}

function wrapped(value: number): number[];
function wrapped(value: string): string[];
function wrapped(value: unknown): unknown[] {
  return [value];
}

function tried(run: () => Shown): void {
  try {
    show("gave", run());
  } catch {
    show("caught");
  }
}

export async function run(): Promise<string> {
  tried(() => pick("size"));
  tried(() => pick("text").length);
  tried(() => new Reader().read("text"));
  tried(() => new Reader().read("size"));
  tried(() => wrapped(1).length);
  show(await later("size"));
  try {
    show(await later("text"));
  } catch {
    show("caught");
  }
  return lines.join(" | ");
}
