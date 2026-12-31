// Template literal types whose parts are not known texts.

type Id = `id-${string}`;
type Length = `${number}px`;
type Big = `${bigint}n`;

const first: Id = "id-7";
const wrong: Id = "key-7";
const wide: Length = "12.5px";
const noNumber: Length = "widepx";
const negative: Big = "-12n";
const noDigits: Big = "1.5n";
const asText: string = first;

function make(name: string, size: number): void {
  const id: Id = `id-${name}`;
  const other: Id = `key-${name}`;
  const length: Length = `${size}px`;
  const lost: Length = `${name}px`;
  const plain = `id-${name}`;
  const fromPlain: Id = plain;
  const kept = `id-${name}` as const;
  const fromKept: Id = kept;
  console.log(id, other, length, lost, fromPlain, fromKept);
}

// One template inside another.
type Pair = `${string}:${string}`;
function widen(three: `${string}:${string}:${string}`, two: Pair): void {
  const pair: Pair = three;
  const back: `${string}:${string}:${string}` = two;
  console.log(pair, back);
}

// `infer` takes a text apart.
type Before<T extends string> = T extends `${infer A}.${infer _}` ? A : T;
type Split<T extends string> = T extends `${infer A},${infer R}` ? [A, ...Split<R>] : [T];
type Head<T extends string> = T extends `${infer A}${infer R}` ? [A, R] : never;
type Digit<T extends string> = T extends `n${infer N extends number}` ? N : never;
type Flag<T extends string> = T extends `is-${infer B extends boolean}` ? B : never;

const before: Before<"one.two"> = "one";
const after: Before<"one.two"> = "two";
const parts: Split<"a,b,c"> = ["a", "b", "c"];
const fewer: Split<"a,b,c"> = ["a", "b"];
const head: Head<"xyz"> = ["x", "yz"];
const digit: Digit<"n42"> = 42;
const badDigit: Digit<"n42"> = 41;
const flag: Flag<"is-true"> = true;
const badFlag: Flag<"is-true"> = false;

// Type parameters inside one.
type Getter<K extends string> = `get-${K}`;
const getter: Getter<"name" | "age"> = "get-age";
const badGetter: Getter<"name" | "age"> = "get-size";

function named<K extends string>(key: K): `on-${K}` {
  return `on-${key}`;
}
const click: "on-click" = named("click");
const badClick: "on-press" = named("click");

declare function cut<T extends string>(text: `${T}/${string}`): T;
const cutText: "left" = cut("left/right");
const badCut: "right" = cut("left/right");
cut("none");

// A union drops the texts that a template of it has.
type Either = "id-1" | Id | "none";
const either: Either = "id-22";
const none: Either = "none";
const neither: Either = "nothing";

console.log(wrong, wide, noNumber, negative, noDigits, asText, before, after, parts, fewer, head);
console.log(digit, badDigit, flag, badFlag, getter, badGetter, click, badClick, cutText, badCut, either, none, neither);
make("a", 1);
widen("a:b:c", "a:b");

// The utility types that change the case of a text, over a text that is not known.
type Shout = Uppercase<string>;
type Title = Capitalize<`${string}!`>;
const loud: Shout = "HEY";
const quiet: Shout = "hey";
const title: Title = "Hi!";
const small: Title = "hi!";
const mixed: Uppercase<`id-${string}`> = "ID-A";
const halved: Uppercase<`id-${string}`> = "ID-a";
const first2: Uncapitalize<`Id-${string}`> = "id-A";
const spoken: string = loud;
function shout<K extends string>(record: Record<Uppercase<K>, number>, key: Uppercase<K>): number {
  return record[key];
}
console.log(quiet, title, small, mixed, halved, first2, spoken, shout<"a">({ A: 1 }, "A"));

// A template between the brackets of an access.
type Getters<K extends string> = { [P in K as `get${P}`]: P };
function read<K extends string>(getters: Getters<K>, key: K): K {
  return getters[`get${key}`];
}
console.log(read);

// `infer` in a template with a union, which is one template for each member.
type Named<T extends string, Mark extends string> = T extends `${Mark}${infer Name}` ? Name : never;
type Parameters2<T extends string> = T extends `${infer One}/${infer Rest}` ? Named<One, "*" | ":"> | Parameters2<Rest>
  : Named<T, "*" | ":">;
const id: Named<":id", "*" | ":"> = "id";
const noId: Named<":id", "*" | ":"> = "name";
const either2: Named<":id" | "*path", "*" | ":"> = "path";
const marked: Named<":id", "" | ":"> = ":id";
const noMark: Named<":id", "" | ":"> = "d";
const last: Parameters2<"/users/:id/*path"> = "path";
const noLast: Parameters2<"/users/:id/*path"> = "users";
console.log(id, noId, either2, marked, noMark, last, noLast);
