interface Tree { readonly value: string; readonly children: readonly Tree[] }
interface Loose { value: string; children: Loose[] }
const sizes: ReadonlyMap<string, ReadonlySet<number>> = comptime(() => new Map<string, Set<number>>([["a", new Set([1])]]));
const held: { readonly by: ReadonlyMap<string, number>; readonly list: readonly { readonly n: number }[] } = comptime(() => ({
  by: new Map([["b", 2]]),
  list: [{ n: 1 }, { n: 2 }],
}));
const tree: Tree = comptime((): Loose => ({ value: "a", children: [{ value: "b", children: [] }] }));
export function run(): string {
  return [
    sizes.get("a")?.has(1), sizes.size, [...sizes.keys()].join(),
    held.by.get("b"), held.by.has("z"), held.list.map((x) => x.n).join("-"),
    tree.children[0]?.value,
  ].join(" ");
}
