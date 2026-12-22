interface Shape {
  area(scale: number): number;
  name?: () => string;
}
const contextual: Shape = {
  area(scale) {
    return scale.toFixed();
  },
  name() {
    return "x";
  },
};
const never: Shape = {
  area() {
    throw new Error("not implemented");
  },
};
const inferred = {
  size() {
    return 1;
  },
  get label() {
    return "a";
  },
};
const size: string = inferred.size();
const label: number = inferred.label;
type Tree = Leaf | Trees;
interface Trees extends Array<Tree> {}
interface Leaf {
  value: number;
}
const trees: Tree = [{ value: 1 }, [{ value: 2 }]];
const excess: Trees = [{ value: 1, more: 2 }];
const wrong: Tree = [{ value: "x" }];
interface Late {
  a?: () => Promise<number>;
  b: () => Promise<string>;
}
function pick(): Late | Date {
  return { a() { return 1; }, b: () => "x" };
}
enum Level { Low, High }
declare const flag: boolean;
const level: Level = flag ? Level.Low : Level.High;
declare function two<T>(a: T, b: T): T;
const joined: Level = two(Level.Low, Level.High);
console.log(contextual, never, size, label, trees, excess, wrong, pick, level, joined);
