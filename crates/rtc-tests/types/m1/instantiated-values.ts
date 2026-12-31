// A generic function or class with its type arguments in place, as a value.
declare function pair<A extends string, B = number>(a: A, b: B): { a: A; b: B };
declare function plain(a: string): number;
declare function either(a: string): string;
declare function either<T>(a: T, b: T): T[];
declare class Box<T extends string | number> {
  constructor(value: T);
  value: T;
  static of: number;
}
declare class Plain {}
const one = pair<"x">;
one("x", 1).b.toFixed();
one("y", 1);
one<"x">("x", 1);
const two = either<number>;
two(1, 2).length;
two("a");
const Texts = Box<string>;
const text: string = new Texts("a").value;
const wrong: number = new Texts("a").value;
new Texts(1);
Texts.of.toFixed();
new (Box<number>)("a");
(pair<"x", string>)("x", 1);
const refused = pair<number>;
const many = pair<"x", 1, 2>;
const none = plain<string>;
const nothing = Plain<string>;
const broken = Box<boolean>;
const made: (a: "x", b: boolean) => { a: "x"; b: boolean } = pair<"x", boolean>;
const unfit: (a: "x", b: boolean) => string = pair<"x", boolean>;
function inside<T extends string>(value: T): T {
  const own = pair<T, T>;
  return own(value, value).b;
}
export { text, wrong, refused, many, none, nothing, broken, made, unfit, inside };
declare const maker: new (label: string) => object;
export const facts: [string, number] = [maker.name, maker.length];
export const lost = maker.missing;
