// A type that names itself is the same in two modules that need its parts in another order.
// @filename: tree.ts
export type Tree = number | readonly Tree[] | (() => Tree);

export function sum(tree: Tree): number {
  if (typeof tree === "number") {
    return tree;
  }
  if (typeof tree === "function") {
    return sum(tree());
  }
  let total = 0;
  for (const one of tree) {
    total += sum(one);
  }
  return total;
}

export function pair(first: Tree, second: Tree): readonly Tree[] {
  return [first, second];
}
// @filename: main.ts
import { pair, sum, type Tree } from "./tree.ts";

const lazy: () => Tree = () => [1, () => 2];

export function run(): string {
  const later = (tree: Tree): (() => Tree) => () => tree;
  return String(sum(pair(lazy, later(pair(3, lazy)))));
}
