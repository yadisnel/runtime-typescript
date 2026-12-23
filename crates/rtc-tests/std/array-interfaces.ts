// An interface that only gives a name to an array type is that array.
class Named {
  constructor(readonly name: string) {}
}

class Longer extends Named {
  constructor(name: string) {
    super(`${name}+`);
  }
}

interface Row extends Array<string | number> {}
interface People extends Array<Named> {}
interface Tree extends Array<Tree> {}
interface Fixed extends ReadonlyArray<number> {}

function put(row: Row, at: number, value: string | number): string {
  row[at] = value;
  row[0] = "first";
  row.push("last");
  return `${row.join()} ${row.length} ${row[at]}`;
}

function depth(tree: Tree): number {
  return tree.reduce((most, inner) => Math.max(most, depth(inner) + 1), 0);
}

function total(list: Fixed): number {
  let sum = 0;
  for (const value of list) {
    sum += value;
  }
  return sum + (list[0] ?? 0);
}

export function run(): string {
  const mixed: (string | number)[] = [1, "b", 3];
  const people: People = [new Longer("a")];
  const longer = [new Longer("b"), new Longer("c")];
  const seen: People = longer;
  seen[0] = new Longer("d");
  people[1] = new Named("e");
  const tree: Tree = [[[]], []];
  tree[1] = [[[]]];
  const lines = [
    put(mixed, 1, 2),
    mixed.join(),
    people.map((one) => one.name).join(),
    longer.map((one) => one.name).join(),
    `${depth(tree)} ${tree.length}`,
    `${total([1, 2])}`,
  ];
  return lines.join("\n");
}
