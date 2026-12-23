// An argument that a method reached through a wider type does not take (JD-036).
type Listener = (event: string) => void;

const lines: string[] = [];

function attempt(name: string, change: () => void): void {
  try {
    change();
    lines.push(`${name} ran`);
  } catch (error) {
    lines.push(`${name} ${error instanceof TypeError ? error.name : "other"}`);
  }
}

const words = new Set<string>(["a"]);
const wider: Set<string | number> = words;
attempt("a word", () => wider.add("b"));
attempt("a number", () => wider.add(1));

const calls: string[] = [];
const first: Listener = (event) => {
  calls.push(event);
};
const counts = new Map<Listener, number>([[first, 1]]);
const open: Map<unknown, number> = counts;
attempt("a function", () => open.set(first, 2));
attempt("a text", () => open.set("first", 2));

export function run(): string {
  for (const listener of counts.keys()) {
    listener("called");
  }
  return `${lines.join("\n")}\n${words.size} ${counts.size} ${open.get(first)} ${calls.join()}`;
}
