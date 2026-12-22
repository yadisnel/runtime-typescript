// Classes and interfaces that name themselves keep their type at any depth, also through utility types.
class Node { next: Node | null = null; constructor(readonly v: number, readonly name = "n") {} }
interface Tree { kids: Tree[]; v: string; }
type Keys = keyof Tree;
type KV = Tree["v"];
type Part = Partial<Tree>;
type RO = { readonly [K in keyof Node]: Node[K] };
type Two = Tree | Node;
interface More extends Tree { extra: Two; }
type OnlyV = Pick<Node, "v">;
class Holder { a: Keys = "v"; b: KV = "s"; c: Part = {}; d: OnlyV = { v: 1 }; tree: Tree & { z: number } = { kids: [], v: "", z: 1 }; readonly m: RO = new Node(1); }
const h = new Holder();
const e1: number = h.b;
const e2: "x" = h.a;
const e3: string = h.d.v;
const e4: string = h.m.v;
const e5: number = h.tree.kids[0]!.kids[0]!.kids[0]!.kids[0]!.kids[0]!.kids[0]!.kids[0]!.kids[0]!.v;
const e6: string = new Node(1).next!.next!.next!.next!.next!.next!.next!.next!.next!.v;
declare const more: More;
const two = more.extra;
if ("kids" in two) { const e7: number = two.v; }
if (two instanceof Node) { const e8: string = two.v; }
const { kids: [k] } = more;
const e9: number = k?.kids[0]?.kids[0]?.kids[0]?.kids[0]?.kids[0]?.v;
h.c.v = 1;
export { e1, e2, e3, e4, e5, e6, e9 };
