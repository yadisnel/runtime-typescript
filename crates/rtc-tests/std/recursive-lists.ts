/** Lists of a type that names itself: their members, their text and the functions that go over them. */
type Tree = (number | Tree)[];
type Nested = Nested[];

function sum(tree: Tree): number {
  return tree.reduce((total: number, item) => total + (typeof item === "number" ? item : sum(item)), 0);
}

function flat(tree: Tree): number[] {
  return tree.flatMap((item) => (typeof item === "number" ? [item] : flat(item)));
}

function depth(list: Nested): number {
  let most = 0;
  for (const inner of list) {
    most = Math.max(most, depth(inner));
  }
  return most + 1;
}

export function run(): string {
  const tree: Tree = [1, [2, [3, 4]], [], 5];
  const nested: Nested = [[], [[], [[]]]];
  const count = (part: Tree): number =>
    part.reduce((total: number, item) => total + (typeof item === "number" ? 1 : count(item)), 0);
  const held: unknown[] = tree;
  const lists = tree.filter((item) => typeof item !== "number");
  return [
    tree.join("-"),
    `${tree}`,
    String(nested),
    nested.join("+"),
    tree.toLocaleString(),
    sum(tree),
    count(tree),
    flat(tree).join("/"),
    depth(nested),
    lists.length,
    tree.slice(1, 2).toString(),
    tree.concat([[6]]).length,
    tree.map((item) => (typeof item === "number" ? item : item.length)).join(),
    [...tree].reverse().join("|"),
    tree.indexOf(5),
    held.map((item) => Array.isArray(item)).join(),
  ].join("\n");
}
