// The path of each text of a tree of objects, written with a mapped type that names itself inside a template.
export type PathOf<M> = { [K in keyof M & string]: M[K] extends string ? K : `${K}.${PathOf<M[K]>}` }[keyof M & string];
type PathUp<M> = { [K in keyof M & string]: M[K] extends string ? K : `${K}.${PathUp<M[K]>}` }[
  & keyof M
  & string];
type Flat<M> = { [K in keyof M & string]: M[K] extends string ? K : "other" }[keyof M & string];

const tree = { hello: "a", cart: { title: "b", deep: { end: "c" } } };
type Tree = typeof tree;

const one: PathOf<Tree> = "hello";
const two: PathOf<Tree> = "cart.title";
const three: PathUp<Tree> = "cart.deep.end";
const wrong: PathOf<Tree> = "cart";
const flat: Flat<Tree> = "other";
const no: Flat<Tree> = "cart";

function read<const M extends object>(from: M, path: PathOf<M>): string {
  return `${path}${Object.keys(from).length}`;
}

export const all = [one, two, three, wrong, flat, no, read(tree, "cart.title"), read(tree, "cart")];
