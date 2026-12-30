// A map whose functions take fewer arguments, where one of functions with more is asked for (008).
import { HashMap } from "rt:collections";

type Answer = (text: string) => string | Promise<string>;

async function answers(all: HashMap<string, Answer>): Promise<string> {
  const lines: string[] = [];
  for (const [name, answer] of all.entries()) {
    lines.push(`${name} ${await answer("text")}`);
  }
  return lines.toSorted().join();
}

function first(all: ReadonlyMap<string, Answer>): string | Promise<string> | undefined {
  return [...all.values()].map((answer) => answer("text"))[0];
}

export async function run(): Promise<string> {
  const fixed = new HashMap<string, () => string>([["a", () => "one"], ["b", () => "two"]]);
  const map = new Map<string, () => string>([["a", () => "three"]]);
  return `${await answers(fixed)} ${await first(map)}`;
}
