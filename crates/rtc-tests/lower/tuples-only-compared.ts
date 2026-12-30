// A conditional type, `Array.isArray` and an overload that does not fit compare a tuple with a `T[]`, and give it to
// nobody. So the values of one map are no copies of the entries of another one.

type Tree = null | boolean | number | string | Tree[] | Node;

class Node {
  readonly #members: Map<string, Tree>;

  constructor(members: Map<string, Tree>) {
    this.#members = members;
  }

  kinds(): string {
    const kinds: string[] = [];
    for (const value of this.#members.values()) {
      kinds.push(Array.isArray(value) ? `list of ${value.length}` : typeof value);
    }
    return kinds.join();
  }
}

type Size<T> = T extends string[] ? "list" : "one";

const size: Size<[string, string]> = "list";

function parts(given: string | [string, string]): number {
  return Array.isArray(given) ? given.length : 1;
}

function shown(list: string[], times: number): string;
function shown(list: readonly [string, string], mark: string): string;
function shown(list: readonly string[], more: number | string): string {
  return `${list.join("-")}${more}`;
}

export function run(): string {
  const names = new Map<string, string>([["a", "1"], ["b", "2"]]);
  const lines: string[] = [size];
  for (const pair of names.entries()) {
    lines.push(`${parts(pair)} ${shown(pair, "!")}`);
  }
  lines.push(new Node(new Map<string, Tree>([["x", 1], ["y", ["z"]], ["w", null]])).kinds());
  return lines.join("\n");
}
