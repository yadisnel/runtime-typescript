// An interface asks for an array, and the classes of the program with a method of that name give a text, an object whose
// properties are all optional, or an array of something else: no object of those classes is ever read through the
// interface, and the program compiles.

interface Named {
  readonly b?: string;
}

interface Lists {
  get(key: string): readonly string[];
}

class Texts {
  readonly #texts = new Map<string, string>([["a", "one"]]);

  get(key: string): string | null {
    return this.#texts.get(key) ?? null;
  }
}

function countOf(lists: Lists | undefined): number {
  return lists === undefined ? 0 : lists.get("a").length;
}

export function run(): string {
  const texts = new Texts();
  const rows = new Map<string, number[]>([["a", [1, 2]]]);
  const names = new Map<string, Named>([["a", { b: "three" }]]);
  return `${countOf(undefined)} ${texts.get("a") ?? "none"} ${texts.get("b") ?? "none"} ${rows.get("a")?.length ?? 0} ${names.get("a")?.b ?? "none"}`;
}
