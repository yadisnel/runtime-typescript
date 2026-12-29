// An `[]` inside an object literal that has the type of a value beside it, or of the variable it is assigned to.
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
  ].join(" ");
}
