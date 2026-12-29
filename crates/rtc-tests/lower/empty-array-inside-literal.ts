// An `[]` inside an object literal that has the type of a value beside it, or of the variable it is assigned to, and one
// that a function gives where an array of a type is asked for.
interface User {
  name: string;
  tags: string[];
  home?: { rooms: number[] } | null;
}

function known(given: User | null): User {
  return given ?? { name: "nobody", tags: [] };
}

function inside(given: User | null, more: boolean): number {
  const user = given ?? { name: "nobody", tags: more ? ["a"] : [], home: { rooms: [] } };
  user.tags.push("b");
  user.home?.rooms.push(4);
  return user.tags.length * 10 + (user.home?.rooms.length ?? 0);
}

function chosen(given: User | null): string {
  const user = given !== null ? given : { name: "chosen", tags: [] };
  user.tags.push(user.name);
  return user.tags.join("+");
}

function assigned(given: User | null): string {
  let user = given;
  if (user === null) {
    user = { name: "assigned", tags: [] };
  }
  user.tags.push("x");
  return `${user.name}${user.tags.length}`;
}

/** An `[]` in the place of a property that a spread gives. */
function emptied(given: User): string {
  const user: User = { ...given, tags: [] };
  user.tags.push("new");
  return `${user.tags} ${given.tags}`;
}

function made<T>(make: () => T): T {
  return make();
}

function filled(texts: string[]): string[] {
  const all = new Map<string, string[]>();
  const listOf = (key: string, make: () => string[]): string[] => {
    const known = all.get(key) ?? make();
    all.set(key, known);
    return known;
  };
  for (const text of texts) {
    listOf(text === "b" ? "b" : "a", () => []).push(text);
  }
  const block = made<string[]>(() => {
    return [];
  });
  block.push("block");
  return [...all].map(([key, own]) => `${key}:${own}`).concat(block);
}

export function run(): string {
  const ana: User = { name: "ana", tags: ["t"] };
  return [
    known(null).tags.length,
    known(ana).name,
    inside(null, true),
    inside(null, false),
    chosen(ana),
    chosen(null),
    assigned(ana),
    assigned(null),
    emptied({ name: "eva", tags: ["old"] }),
    filled(["ab", "b", "ac"]).join(" "),
  ].join(" ");
}
