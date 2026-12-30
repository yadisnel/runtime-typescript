// `URLSearchParams` asks whether what it is given is a list, and gives no entry of its own to an array: the lists in the
// values of a map are no copies of the entries of another one.
import { style } from "rt:cli";

type Tree = null | boolean | number | string | Tree[] | Branch;

class Branch {
  readonly #members: Map<string, Tree>;

  constructor(members: Map<string, Tree>) {
    this.#members = members;
  }

  text(): string {
    const texts: string[] = [];
    for (const value of this.#members.values()) {
      texts.push(Array.isArray(value) ? `[${value.length}]` : typeof value);
    }
    return texts.join(" ");
  }
}

function tool(): number {
  return 1;
}
tool.label = "hammer";

function bare(): number {
  return 2;
}

/** The names and the values of `text`, with an empty text for a group that is missing. */
function settings(text: string): string[] {
  return [...text.matchAll(/"([A-Z]+)=?([^"]+)?"/g)].map(([, name = "", value = ""]) => `${name}:${value}`);
}

export function run(): string {
  void style;
  const lines = [new Branch(new Map<string, Tree>([["id", 7], ["tags", ["a", "b"]], ["none", null]])).text()];
  for (const pair of new URLSearchParams([["a", "1"], ["b", "2"]]).entries()) {
    lines.push(`${pair.length} ${pair.join("=")}`);
  }
  for (const [name, label] of new Map<string, string>([["x", "y"]]).entries()) {
    lines.push(`${name} ${label}`);
  }
  lines.push(settings('"HOME=/root" "PATH=/bin" "EMPTY"').join());
  // A function has the properties that the program gave it.
  lines.push(JSON.stringify({ id: tool(), ...tool }), JSON.stringify({ id: bare(), ...bare }));
  return lines.join("\n");
}
