class Flags {
  next() {
    return { value: true, done: false };
  }
  [Symbol.iterator]() {
    return this;
  }
}
class Texts {
  next() {
    return { value: "", done: false };
  }
  [Symbol.iterator]() {
    return this;
  }
}
class Plain {}

function rest(...all: (boolean | number)[]): void {
  all.length;
}
function first<T>(...all: T[]): T | undefined {
  return all[0];
}
class Holder<T> {
  constructor(...all: T[]) {
    all.length;
  }
}
rest(...new Flags(), ...new Texts());
first(...new Flags(), ...new Texts());
new Holder(...new Flags(), ...new Texts());
new Holder(...new Flags(), ...[...new Texts()]);
for (const text of new Texts()) {
  const wrong: number = text;
  rest(wrong);
}
for (const none of new Plain()) {
  none;
}
const [one] = new Texts();
const size: string = one;

function* delegated() {
  yield* delegated;
}
interface TwoWays extends Iterator<number>, Iterable<string> {}
function* wrong(): TwoWays {}
interface OneWay extends Iterable<string> {}
function* right(): OneWay {}

type Tree = Leaf | Trees;
interface Trees extends Array<Tree> {}
interface Leaf {
  name: string;
}
const tree: Tree = [{ name: "a" }];
const trees: Trees = [];
trees.push({ name: "b" });
trees.push({ name: 1 });
trees[0].name;
const list: Tree[] = trees;
const none: Trees = {};
export { delegated, wrong, right, size, tree, list, none };
