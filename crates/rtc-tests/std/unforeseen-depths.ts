// Two types whose objects take the same bytes, one with a text where the other one has an object, two levels inside an
// object, an array and a `Map`. An alias with the wider type lets one in the place of the other; the code that reads the
// text throws, and so does the one that reads the object.
// @requests: 3
type Word = { x: string };
type Deep = { x: { deep: string } };
type Words = { d: { x: string } };

let keptWord: Word | undefined;
let keptDeep: Deep | undefined;

function text(from: string): string {
  return `${from} of the request`;
}

function attempt(name: string, action: () => unknown): string {
  try {
    return `${name} ${String(action())}`;
  } catch (error) {
    return `${name} ${error instanceof TypeError ? "TypeError" : "another error"}`;
  }
}

function deepIn(holder: { a: { d: Word } }): { a: { d: Word } } {
  const wide: { a: { d: Word | Deep } } = holder;
  wide.a.d = { x: { deep: text("deep") } };
  return holder;
}

function wordIn(holder: { a: { d: Deep } }): { a: { d: Deep } } {
  const wide: { a: { d: Word | Deep } } = holder;
  wide.a.d = { x: text("word") };
  return holder;
}

function objects(): string[] {
  return [
    attempt("object", () => deepIn({ a: { d: { x: "a" } } }).a.d.x),
    attempt("object-length", () => deepIn({ a: { d: { x: "a" } } }).a.d.x.length),
    attempt("object-kept", () => {
      keptWord = { x: deepIn({ a: { d: { x: "a" } } }).a.d.x };
      return "kept";
    }),
    attempt("object-back", () => wordIn({ a: { d: { x: { deep: "a" } } } }).a.d.x.deep),
    attempt("object-back-kept", () => {
      keptDeep = { x: wordIn({ a: { d: { x: { deep: "a" } } } }).a.d.x };
      return "kept";
    }),
  ];
}

function lists(): string[] {
  const words: Word[][] = [[{ x: "a" }]];
  const wide: (Word | Deep)[][] = words;
  wide[0]?.push({ x: { deep: text("deep") } });
  const holders: Words[] = [{ d: { x: "a" } }];
  const wideHolders: { d: Word | Deep }[] = holders;
  for (const holder of wideHolders) holder.d = { x: { deep: text("deep") } };
  return [
    attempt("list", () => words[0]?.[1]?.x),
    attempt("list-first", () => words[0]?.[0]?.x),
    attempt("list-mapped", () => words.map((inner) => inner.map((one) => one.x).join()).join()),
    attempt("list-field", () => holders[0]?.d.x),
  ];
}

function maps(): string[] {
  const words = new Map<string, Map<string, Word>>([["a", new Map([["b", { x: "a" }]])]]);
  const wide: Map<string, Map<string, Word | Deep>> = words;
  wide.get("a")?.set("c", { x: { deep: text("deep") } });
  const read = () => {
    let all = "";
    for (const one of words.get("a")?.values() ?? []) all += one.x;
    return all;
  };
  return [
    attempt("map", () => words.get("a")?.get("c")?.x),
    attempt("map-first", () => words.get("a")?.get("b")?.x),
    attempt("map-walk", read),
  ];
}

/** Names do not make types: these three are one, and an object of any of them goes where another one is asked for. */
interface Named {
  d: { x: string };
}
type Renamed = Named;

function names(): string[] {
  const literal = { d: { x: text("x") } };
  const named: Named = literal;
  const renamed: Renamed = named;
  const words: Words = renamed;
  return [attempt("names", () => words.d.x)];
}

export function run(): string {
  const all = [...objects(), ...lists(), ...maps(), ...names()];
  return [...all, `${keptWord === undefined} ${keptDeep === undefined}`].join("\n");
}
